use super::form::{Form, form};
use super::place::has_null_safe;
use super::{Builder, name};
use crate::declaration::{Declaration, Shape};
use crate::language::Mode;
use crate::late::{Base, Instruction, Late, LatePlace, Place};
use mago_names::scope::NamespaceScope;
use mago_span::HasSpan;
use mago_syntax::cst::{
    Constant, Declare, DeclareBody, DeclareItem, Expression, Global, HaltCompiler, Inline, InlineKind, Literal, Namespace, NamespaceBody, Return, Statement,
    Static, StaticItem, Unset,
};
use twa_ir::graph::{End, Line, Name, Operand, Reach};

impl Builder<'_, '_> {
    pub fn hoist(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Namespace(namespace) => {
                    self.enter_namespace(namespace);
                    self.hoist(namespace_statements(namespace));
                    self.enter_no_namespace();
                }
                Statement::Block(block) => self.hoist(block.statements.as_slice()),
                Statement::Declare(declare) => self.declare_items(declare),
                Statement::Function(function) => self.function(function),
                Statement::Class(class) => self.hoist_class(self.class_heading(class)),
                Statement::Interface(class) => self.hoist_class(self.interface_heading(class)),
                Statement::Trait(class) => self.hoist_class(self.trait_heading(class)),
                Statement::Enum(class) => self.hoist_class(self.enum_heading(class)),
                Statement::HaltCompiler(halt) => {
                    let offset = Operand::int(i64::from(halt_end(halt)));
                    self.declare(Declaration::Constant("__COMPILER_HALT_OFFSET__".into()), Some(offset), self.unit.line(halt));
                }
                Statement::Use(item) => self.unit.scope.borrow_mut().populate_from_use(item),
                Statement::OpeningTag(_)
                | Statement::ClosingTag(_)
                | Statement::Inline(_)
                | Statement::Constant(_)
                | Statement::Goto(_)
                | Statement::Label(_)
                | Statement::Try(_)
                | Statement::Foreach(_)
                | Statement::For(_)
                | Statement::While(_)
                | Statement::DoWhile(_)
                | Statement::Continue(_)
                | Statement::Break(_)
                | Statement::Switch(_)
                | Statement::If(_)
                | Statement::Return(_)
                | Statement::Expression(_)
                | Statement::Echo(_)
                | Statement::EchoTag(_)
                | Statement::Global(_)
                | Statement::Static(_)
                | Statement::Unset(_)
                | Statement::Noop(_) => {}
                _ => {}
            }
        }
    }

    pub fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement, false);
        }
    }

    pub fn top_statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement, true);
        }
    }

    pub fn statement(&mut self, statement: &Statement, is_top: bool) {
        let line = self.unit.line(statement);
        match statement {
            Statement::OpeningTag(_) | Statement::ClosingTag(_) | Statement::Noop(_) => {}
            Statement::Use(item) => self.unit.scope.borrow_mut().populate_from_use(item),
            Statement::Inline(inline) => self.inline(inline, line),
            Statement::Namespace(namespace) => {
                self.enter_namespace(namespace);
                self.top_statements(namespace_statements(namespace));
                self.enter_no_namespace();
            }
            Statement::Class(class) => self.declare_class(self.class_heading(class)),
            Statement::Interface(class) => self.declare_class(self.interface_heading(class)),
            Statement::Trait(class) => self.declare_class(self.trait_heading(class)),
            Statement::Enum(class) => self.declare_class(self.enum_heading(class)),
            Statement::Block(block) if is_top => self.top_statements(block.statements.as_slice()),
            Statement::Block(block) => self.statements(block.statements.as_slice()),
            Statement::Constant(constant) => self.constants(constant),
            Statement::Function(_) if is_top => {}
            Statement::Function(function) => self.function(function),
            Statement::Declare(declare) => self.declare_statement(declare, is_top),
            Statement::Goto(goto) => self.goto(self.checked_label(goto.label.value, line), line),
            Statement::Label(label) => self.label(self.checked_label(label.name.value, line), line),
            Statement::Try(statement) => self.try_statement(statement),
            Statement::Foreach(statement) => self.foreach(statement),
            Statement::For(statement) => self.for_loop(statement),
            Statement::While(statement) => self.while_loop(statement),
            Statement::DoWhile(statement) => self.do_while(statement),
            Statement::Continue(statement) => self.jump_out(statement.level, false, line),
            Statement::Break(statement) => self.jump_out(statement.level, true, line),
            Statement::Switch(statement) => self.switch(statement),
            Statement::If(statement) => self.if_statement(statement),
            Statement::Return(statement) => self.return_statement(statement, line),
            Statement::Expression(statement) => self.expression_statement(statement.expression),
            Statement::Echo(echo) => self.echo(echo.values.iter()),
            Statement::EchoTag(echo) => self.echo(echo.values.iter()),
            Statement::Global(global) => self.global(global),
            Statement::Static(statics) => self.static_variables(statics),
            Statement::HaltCompiler(_) => self.end(End::Return(Operand::ABSENT), line),
            Statement::Unset(unset) => self.unset(unset),
            _ => {
                self.unknown("Statement", "a statement kind of a later parser", Reach::Frame, line);
            }
        }
    }

    fn checked_label(&self, label: &[u8], line: Line) -> Name {
        if label.eq_ignore_ascii_case(b"exit") || label.eq_ignore_ascii_case(b"die") {
            self.unit.unknown(line, "PHP does not accept exit as a name");
        }

        name(label)
    }

    fn enter_namespace(&mut self, namespace: &Namespace) {
        *self.unit.namespace.borrow_mut() = namespace.name.as_ref().map_or_else(|| "".into(), |identifier| name(identifier.value()));
        *self.unit.scope.borrow_mut() = NamespaceScope::new(namespace.name.as_ref().map(|identifier| identifier.value().to_vec()));
    }

    fn enter_no_namespace(&mut self) {
        *self.unit.namespace.borrow_mut() = "".into();
        *self.unit.scope.borrow_mut() = NamespaceScope::global();
    }

    fn expression_statement(&mut self, expression: &Expression) {
        self.expression(expression);
    }

    fn inline(&mut self, inline: &Inline, line: Line) {
        match inline.kind {
            InlineKind::Text => {
                let before = &self.unit.file.contents[..inline.span.start.offset as usize];
                let after_tag = inline.value.strip_prefix(b"\r\n").or_else(|| inline.value.strip_prefix(b"\n"));
                let text = after_tag.filter(|_| before.ends_with(b"?>")).unwrap_or(inline.value);
                if !text.is_empty() {
                    self.print(Operand::text(text), line);
                }
            }
            InlineKind::Shebang => {}
        }
    }

    fn echo<'e>(&mut self, values: impl Iterator<Item = &'e &'e Expression<'e>>) {
        for value in values {
            let line = self.unit.line(*value);
            let value = self.expression(value);
            self.print(value, line);
        }
    }

    fn constants(&mut self, constant: &Constant) {
        for item in constant.items.iter() {
            let outer = std::mem::replace(&mut self.shape, Shape::Value);
            let value = self.expression(item.value);
            self.shape = outer;
            self.declare(Declaration::Constant(self.unit.declared(&item.name)), Some(value), self.unit.line(item));
        }
    }

    fn declare_items(&mut self, declare: &Declare) {
        for DeclareItem { name: key, value, .. } in declare.items.iter() {
            if key.value.eq_ignore_ascii_case(b"strict_types") {
                self.unit.is_strict.set(matches!(value, Expression::Literal(Literal::Integer(integer)) if integer.value == Some(1)));
            }
        }
    }

    fn declare_statement(&mut self, declare: &Declare, is_top: bool) {
        self.declare_items(declare);
        for item in declare.items.iter() {
            let key = item.name.value.to_ascii_lowercase();
            if key != b"strict_types" {
                let reach = if key == b"ticks" { Reach::Frame } else { Reach::Nothing };
                self.unknown("DeclareItem", &format!("declare({})", String::from_utf8_lossy(&key)), reach, self.unit.line(item));
            }
        }
        match &declare.body {
            DeclareBody::Statement(statement) => self.statement(statement, is_top),
            DeclareBody::ColonDelimited(body) => self.statements(body.statements.as_slice()),
        }
    }

    fn return_statement(&mut self, statement: &Return, line: Line) {
        let absent = if self.has_result { Operand::ABSENT } else { Operand::NULL };
        let value = statement.value.map_or(absent, |value| self.returned(value, line));
        let value = self.checked(value, line);
        self.leave(0, line, &mut |builder| builder.end(End::Return(value.clone()), line));
    }

    pub fn checked(&mut self, value: Operand, line: Line) -> Operand {
        if self.has_result { self.emit(Late::Result(value), line) } else { value }
    }

    pub fn returned(&mut self, value: &Expression, line: Line) -> Operand {
        if self.returns_reference && has_null_safe(value) {
            self.unit.fatal(line, "Cannot take reference of a nullsafe chain");
        }
        if self.returns_reference && self.is_place(value) {
            let place = self.place(value);

            return self.emit(Instruction::Refer(place), line);
        }
        let value = self.expression(value);

        if self.has_final() { self.frozen(value, line) } else { value }
    }

    fn global(&mut self, global: &Global) {
        for variable in global.variables.iter() {
            let line = self.unit.line(variable);
            let target = self.variable_place(variable);
            let key = match &target.base {
                base if self.is_receiver(base) => return self.unit.fatal(line, "Cannot use $this as global variable"),
                Base::Slot(slot) => Operand::text(self.slots[*slot].as_bytes()),
                Base::Late(LatePlace::NamedSlot(operand)) => operand.clone(),
                Base::Global(_)
                | Base::Value(_)
                | Base::Late(LatePlace::Global(_) | LatePlace::Globals | LatePlace::Permanent(_) | LatePlace::ClassField { .. }) => {
                    return self.unit.fatal(line, "Cannot use auto-global as global variable");
                }
            };
            let cell = self.emit(Instruction::Refer(Place::from(Base::Late(LatePlace::Global(key)))), line);
            self.emit(Instruction::Bind(target, cell), line);
        }
    }

    fn static_variables(&mut self, statics: &Static) {
        for item in statics.items.iter() {
            let line = self.unit.line(item);
            let (variable, value) = match item {
                StaticItem::Abstract(item) => (&item.variable, None),
                StaticItem::Concrete(item) => (&item.variable, Some(item.value)),
            };
            let target = self.direct(variable.name);
            let key = super::name(variable.name.strip_prefix(b"$").unwrap_or(variable.name));
            if self.is_receiver(&target.base) {
                return self.unit.fatal(line, "Cannot use $this as static variable");
            }
            if !self.statics.insert(key.clone()) {
                return self.unit.fatal(line, format!("Duplicate declaration of static variable ${key}"));
            }
            let slot = Place::from(Base::Late(LatePlace::Permanent(key.clone())));
            if let Some(value) = value {
                let (fresh, ready) = (self.block(), self.block());
                let exists = self.load(slot.clone(), Mode::Exists, line);
                self.branch(exists, ready, fresh, line);
                self.start(fresh);
                let value = self.expression(value);
                let still_fresh = self.block();
                let exists = self.load(slot.clone(), Mode::Exists, line);
                self.branch(exists, ready, still_fresh, line);
                self.start(still_fresh);
                self.store(slot.clone(), value, line);
                self.jump_into(ready, line);
            }
            let cell = self.emit(Instruction::Refer(slot), line);
            self.emit(Instruction::Bind(target, cell), line);
        }
    }

    fn unset(&mut self, unset: &Unset) {
        for value in unset.values.iter() {
            let line = self.unit.line(*value);
            if matches!(form(value), Form::Append(_)) {
                self.unit.fatal(line, "Cannot use [] for unsetting");
            }
            let place = self.place(value);
            match (&place.base, place.links.last()) {
                (base, None) if self.is_receiver(base) => self.unit.fatal(line, "Cannot unset $this"),
                _ => {
                    self.check_writable(value, line);
                    self.emit(Instruction::Unset(place), line);
                }
            }
        }
    }

    pub fn require_function(&mut self, line: Line) -> bool {
        let is_function = !matches!(self.shape, Shape::Main | Shape::Value);
        if !is_function {
            self.unit.fatal(line, "The \"yield\" expression can only be used inside a function");
        }

        is_function
    }
}

fn namespace_statements<'s, 'a>(namespace: &'s Namespace<'a>) -> &'s [Statement<'a>] {
    match &namespace.body {
        NamespaceBody::Implicit(body) => body.statements.as_slice(),
        NamespaceBody::BraceDelimited(block) => block.statements.as_slice(),
    }
}

fn halt_end(halt: &HaltCompiler) -> u32 {
    halt.span().end.offset
}
