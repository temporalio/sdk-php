use super::Builder;
use super::check::{folded, plain};
use super::form::{Form, form};
use crate::language::{Mode, Operator};
use crate::late::{Callee, ClassReference, Instruction, Late};
use crate::rows::{Inclusion, Relative};
use mago_syntax::cst::{
    Access, Argument, ArgumentList, ArrayElement, ClassConstantAccess, ClassLikeConstantSelector, ConstantAccess, Construct, Expression, Instantiation,
    MagicConstant, Pipe, Yield,
};
use twa_ir::graph::{End, Line, Operand, Reach};

impl Builder<'_, '_> {
    pub fn expression(&mut self, expression: &Expression) -> Operand {
        self.guarded_read(expression, Mode::Value)
    }

    pub fn plain(&mut self, expression: &Expression) -> Operand {
        let line = self.unit.line(expression);
        match expression {
            Expression::Variable(_)
            | Expression::ArrayAccess(_)
            | Expression::ArrayAppend(_)
            | Expression::Access(Access::Property(_) | Access::StaticProperty(_)) => self.link(expression, Mode::Value),
            Expression::Access(Access::NullSafeProperty(access)) => self.null_safe(access, line),
            Expression::Access(Access::ClassConstant(access)) => self.class_constant(access),
            Expression::Call(call) => self.call(call, line),
            Expression::Parenthesized(inner) => self.guarded_read(inner.expression, self.guard),
            Expression::Binary(binary) => self.binary(binary),
            Expression::UnaryPrefix(unary) => self.prefix(unary),
            Expression::UnaryPostfix(unary) => self.postfix(unary),
            Expression::Literal(literal) => self.literal(literal),
            Expression::CompositeString(text) => self.composite(text),
            Expression::Assignment(assignment) => self.assignment(assignment),
            Expression::Conditional(conditional) => self.conditional(conditional),
            Expression::Array(array) => self.array(array.elements.as_slice(), line),
            Expression::LegacyArray(array) => self.array(array.elements.as_slice(), line),
            Expression::List(_) => {
                self.unit.unknown(line, "PHP does not accept list() outside an assignment");

                Operand::NULL
            }
            Expression::AnonymousClass(class) => self.anonymous_class(class),
            Expression::Closure(closure) => self.closure(closure),
            Expression::ArrowFunction(function) => self.arrow_function(function),
            Expression::ConstantAccess(access) => self.constant(access),
            Expression::Identifier(identifier) => Operand::text(self.unit.resolved(identifier).as_bytes()),
            Expression::Match(expression) => self.match_expression(expression),
            Expression::Yield(expression) => self.yield_expression(expression),
            Expression::Construct(construct) => self.construct(construct),
            Expression::Throw(throw) => self.throw(throw),
            Expression::Clone(clone) => {
                let object = self.expression(clone.object);

                self.emit(Late::Clone(object), line)
            }
            Expression::PartialApplication(application) => self.partial_application(application),
            Expression::Parent(_) => self.scope_name(ClassReference::Relative(Relative::Parent), line),
            Expression::Static(_) => self.scope_name(ClassReference::Relative(Relative::Late), line),
            Expression::Self_(_) => self.scope_name(ClassReference::Relative(Relative::Scope), line),
            Expression::Instantiation(instantiation) => self.instantiation(instantiation),
            Expression::MagicConstant(constant) => self.magic(constant, line),
            Expression::Pipe(pipe) => self.pipe(pipe, line),
            Expression::Error(_) => self.unknown("Error", "a source part that the parser does not know", Reach::Frame, line),
            _ => self.unknown("Expression", "an expression kind of a later parser", Reach::Frame, line),
        }
    }

    fn scope_name(&mut self, class: ClassReference, line: Line) -> Operand {
        self.emit(Late::ClassConstant { class, name: Operand::text("class") }, line)
    }

    fn array(&mut self, elements: &[ArrayElement], line: Line) -> Operand {
        self.check_unpacked(elements, line);
        let into = self.register();
        self.emit_into(into, Instruction::Compute(Operator::Array.row(), vec![]), line);
        let array = Operand::Register(into);
        let mut last_line = line;
        for element in elements {
            let line = self.unit.line(element);
            match element {
                ArrayElement::KeyValue(element) => {
                    let key = self.expression(element.key);
                    self.array_item(&array, Some(key), element.value, line);
                }
                ArrayElement::Value(element) => self.array_item(&array, None, element.value, line),
                ArrayElement::Variadic(element) => {
                    let value = self.expression(element.value);
                    self.emit_into(into, Instruction::Compute(Operator::Spread.row(), vec![array.clone(), value]), line);
                }
                ArrayElement::Missing(_) => self.unit.fatal(last_line, "Cannot use empty array elements in arrays"),
            }
            last_line = line;
        }

        array
    }

    fn check_unpacked(&self, elements: &[ArrayElement], line: Line) {
        let mut wrong = None;
        for element in elements {
            let is_folded = match element {
                ArrayElement::KeyValue(element) => folded(element.key).is_some() && folded(element.value).is_some(),
                ArrayElement::Value(element) => folded(element.value).is_some(),
                ArrayElement::Variadic(element) => {
                    wrong = wrong.or(folded(element.value));

                    folded(element.value).is_some()
                }
                ArrayElement::Missing(_) => false,
            };
            if !is_folded {
                return;
            }
        }
        if let Some(kind) = wrong {
            self.unit.fatal(line, format!("Only arrays and Traversables can be unpacked, {kind} given"));
        }
    }

    fn constant(&mut self, access: &ConstantAccess) -> Operand {
        let resolved = self.unit.resolved(&access.name);
        let fallback = self.unit.fallback(&access.name);
        let last = resolved.rsplit('\\').next().unwrap_or(&resolved).to_ascii_lowercase();
        let is_plain = !resolved.contains('\\') || fallback.is_some();
        match last.as_str() {
            "true" if is_plain => Operand::bool(true),
            "false" if is_plain => Operand::bool(false),
            "null" if is_plain => Operand::NULL,
            _ => self.emit(Late::Constant(std::iter::once(resolved).chain(fallback).collect()), self.unit.line(access)),
        }
    }

    pub fn class_constant(&mut self, access: &ClassConstantAccess) -> Operand {
        let line = self.unit.line(access);
        self.check_constant_class(access.class, &access.constant, line);
        self.check_name_of_value(access.class, &access.constant, line);
        let class = self.whole_class_reference(access.class);
        let constant = match &access.constant {
            ClassLikeConstantSelector::Identifier(identifier) => Operand::text(identifier.value),
            ClassLikeConstantSelector::Expression(selector) => self.expression(selector.expression),
            ClassLikeConstantSelector::Missing(_) => return self.unknown("ClassLikeConstantSelector", "a constant without a name", Reach::Nothing, line),
        };
        let is_name = super::constant_text(&constant).is_some_and(|constant| constant.eq_ignore_ascii_case("class"));
        match class {
            ClassReference::Named(name) if is_name => Operand::text(name.as_bytes()),
            class if is_name => self.scope_name(class, line),
            class => self.emit(Late::ClassConstant { class, name: constant }, line),
        }
    }

    fn check_name_of_value(&self, class: &Expression, constant: &ClassLikeConstantSelector, line: Line) {
        let is_name = matches!(constant, ClassLikeConstantSelector::Identifier(identifier) if identifier.value.eq_ignore_ascii_case(b"class"));
        let Some(kind) = folded(class).filter(|_| is_name) else { return };
        let is_written = matches!(plain(class), Expression::Literal(_)) && kind != "string";
        self.unit.fatal(line, if is_written { "Illegal class name".into() } else { format!("Cannot use \"::class\" on {kind}") });
    }

    fn check_constant_class(&self, class: &Expression, constant: &ClassLikeConstantSelector, line: Line) {
        if !self.is_constant() {
            return;
        }
        let is_name = matches!(constant, ClassLikeConstantSelector::Identifier(identifier) if identifier.value.eq_ignore_ascii_case(b"class"));
        let is_literal = folded(class).is_some() || matches!(plain(class), Expression::Array(_) | Expression::LegacyArray(_));
        match form(class) {
            Form::Late if is_name => self.unit.fatal(line, "static::class cannot be used for compile-time class name resolution"),
            Form::Late => self.unit.fatal(line, "\"static::\" is not allowed in compile-time constants"),
            Form::Scope if is_name => self.check_scope("self", line),
            Form::Parent if is_name => self.check_scope("parent", line),
            Form::Name(_) | Form::Scope | Form::Parent => {}
            _ if is_name => self.unit.fatal(line, "(expression)::class cannot be used in constant expressions"),
            _ if !is_literal => self.unit.fatal(line, "Dynamic class names are not allowed in compile-time class constant references"),
            _ => {}
        }
    }

    fn magic(&mut self, constant: &MagicConstant, line: Line) -> Operand {
        let class = self.context.class.clone().unwrap_or_else(|| "".into());
        let function = self.context.function.clone().unwrap_or_else(|| "".into());
        match constant {
            MagicConstant::Line(_) => Operand::int(i64::from(line)),
            MagicConstant::File(_) => Operand::text(self.unit.path.as_bytes()),
            MagicConstant::Directory(_) => Operand::text(self.unit.path.rsplit_once('/').map_or(".", |(folder, _)| folder)),
            MagicConstant::Trait(_) => Operand::text(if self.context.is_trait { &*class } else { "" }),
            MagicConstant::Class(_) if self.context.is_trait => self.scope_name(ClassReference::Relative(Relative::Scope), line),
            MagicConstant::Class(_) => Operand::text(class.as_bytes()),
            MagicConstant::Function(_) => Operand::text(function.as_bytes()),
            MagicConstant::Method(_) if self.context.is_closure || class.is_empty() || function.is_empty() => Operand::text(function.as_bytes()),
            MagicConstant::Method(_) => Operand::text(format!("{class}::{function}")),
            MagicConstant::Property(_) => Operand::text(self.context.property.clone().unwrap_or_else(|| "".into()).as_bytes()),
            MagicConstant::Namespace(_) => Operand::text(self.unit.namespace.borrow().as_bytes()),
        }
    }

    fn yield_expression(&mut self, expression: &Yield) -> Operand {
        let line = self.unit.line(expression);
        if !self.require_function(line) {
            return Operand::NULL;
        }
        self.is_generator = true;
        let (key, value) = match expression {
            Yield::Value(value) => (None, value.value),
            Yield::Pair(pair) => (Some(self.expression(pair.key)), Some(pair.value)),
            Yield::From(from) => {
                if self.returns_reference {
                    self.unit.fatal(line, "Cannot use \"yield from\" inside a by-reference generator");
                }
                let source = self.expression(from.iterator);
                let (into, next) = (self.register(), self.block());
                self.end(End::Suspend { value: source, key: None, delegates: true, into, next }, line);
                self.start(next);

                return Operand::Register(into);
            }
        };
        let value = value.map_or(Operand::ABSENT, |value| self.returned(value, line));
        let (into, next) = (self.register(), self.block());
        self.end(End::Suspend { value, key, delegates: false, into, next }, line);
        self.start(next);

        Operand::Register(into)
    }

    fn construct(&mut self, construct: &Construct) -> Operand {
        let line = self.unit.line(construct);
        match construct {
            Construct::Isset(isset) => {
                let (end, result) = (self.block(), self.register());
                for value in isset.values.iter() {
                    let line = self.unit.line(*value);
                    let is_variable = matches!(
                        form(value),
                        Form::Variable(_) | Form::Element(_) | Form::Append(_) | Form::Property(_) | Form::StaticProperty(_) | Form::NullSafeProperty
                    );
                    if !is_variable {
                        self.unit.fatal(line, "Cannot use isset() on the result of an expression (you can use \"null !== expression\" instead)");
                    }
                    let value = self.guarded_read(value, Mode::IsSet);
                    self.copy_into(result, value, line);
                    let next = self.block();
                    self.branch(Operand::Register(result), next, end, line);
                    self.start(next);
                }
                self.jump_into(end, line);

                Operand::Register(result)
            }
            Construct::Empty(empty) => self.guarded_read(empty.value, Mode::IsEmpty),
            Construct::Eval(eval) => self.evaluate(Inclusion::Eval, eval.value, line),
            Construct::Include(include) => self.evaluate(Inclusion::Include, include.value, line),
            Construct::IncludeOnce(include) => self.evaluate(Inclusion::IncludeOnce, include.value, line),
            Construct::Require(require) => self.evaluate(Inclusion::Require, require.value, line),
            Construct::RequireOnce(require) => self.evaluate(Inclusion::RequireOnce, require.value, line),
            Construct::Print(print) => {
                let value = self.expression(print.value);
                self.print(value, line);

                Operand::int(1)
            }
            Construct::Exit(exit) => self.exit(exit.arguments.as_ref(), line),
            Construct::Die(die) => self.exit(die.arguments.as_ref(), line),
        }
    }

    fn evaluate(&mut self, inclusion: Inclusion, value: &Expression, line: Line) -> Operand {
        let value = self.expression(value);

        self.emit(Late::Evaluate(inclusion, value), line)
    }

    fn exit(&mut self, arguments: Option<&ArgumentList>, line: Line) -> Operand {
        let first = arguments.and_then(|list| list.arguments.iter().next());
        let value = first.map_or(Operand::int(0), |argument| match argument {
            Argument::Positional(argument) => self.expression(argument.value),
            Argument::Named(argument) => self.expression(argument.value),
        });
        self.end(End::Exit(value), line);

        Operand::NULL
    }

    fn instantiation(&mut self, instantiation: &Instantiation) -> Operand {
        let class = self.whole_class_reference(instantiation.class);

        self.new_object(class, instantiation.argument_list.as_ref(), self.unit.line(instantiation.class))
    }

    fn pipe(&mut self, pipe: &Pipe, line: Line) -> Operand {
        let input = self.expression(pipe.input);
        let input = self.frozen(input, line);
        let callable = self.expression(pipe.callable);

        self.call_one(Callee::Value(callable), input, line)
    }
}
