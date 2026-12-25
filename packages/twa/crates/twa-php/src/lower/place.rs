use super::check::plain;
use super::form::{Form, form};
use super::function::is_auto_global;
use super::{Builder, Chain, Shape, name};
use crate::language::{Mode, Operator};
use crate::late::{Base, ClassReference, LatePlace, Place};
use crate::rows::Relative;
use mago_syntax::cst::{Access, Call, ClassLikeMemberSelector, Expression, NullSafePropertyAccess, Variable};
use twa_ir::graph::{Constant, Line, Link, Operand, Reach};

impl Builder<'_, '_> {
    pub fn is_place(&self, expression: &Expression) -> bool {
        let is_place = matches!(
            form(expression),
            Form::Variable(_) | Form::Element(_) | Form::Append(_) | Form::Property(_) | Form::StaticProperty(_) | Form::NullSafeProperty
        );

        is_place && !has_null_safe(expression)
    }

    pub fn direct(&mut self, variable: &[u8]) -> Place {
        let bare = name(variable.strip_prefix(b"$").unwrap_or(variable));
        let base = match &*bare {
            "GLOBALS" => Base::Late(LatePlace::Globals),
            _ if is_auto_global(&bare) => Base::Global(bare),
            _ => Base::Slot(self.slot(bare)),
        };

        base.into()
    }

    pub fn variable_place(&mut self, variable: &Variable) -> Place {
        let base = match variable {
            Variable::Direct(direct) => return self.direct(direct.name),
            Variable::Indirect(indirect) => self.expression(indirect.expression),
            Variable::Nested(nested) => self.variable(nested.variable),
        };

        Base::Late(LatePlace::NamedSlot(base)).into()
    }

    pub fn variable(&mut self, variable: &Variable) -> Operand {
        let line = self.unit.line(variable);
        let place = self.variable_place(variable);

        self.value_of(place, line)
    }

    fn value_of(&mut self, place: Place, line: Line) -> Operand {
        match place.base {
            Base::Slot(slot) if place.links.is_empty() => Operand::Slot(slot),
            _ => self.load(place, Mode::Value, line),
        }
    }

    pub fn place(&mut self, expression: &Expression) -> Place {
        let line = self.unit.line(expression);
        match form(expression) {
            Form::Variable(variable) => self.variable_place(variable),
            Form::Element(access) => {
                let base = self.place(access.array);
                let index = self.expression(access.index);

                element(base, index)
            }
            Form::Append(append) => {
                let base = self.place(append.array);
                if matches!(base, Place { base: Base::Late(LatePlace::Globals), ref links } if links.is_empty()) {
                    self.unit.fatal(line, "Cannot append to $GLOBALS");
                }

                base.with(Link::Append)
            }
            Form::Property(access) => {
                let base = self.place(access.object);
                let property = self.selector(&access.property);
                self.mark_backing(&base, &property);

                base.with(Link::Field(property))
            }
            Form::StaticProperty(access) => {
                let class = self.class_reference(access.class);
                let name = self.static_name(&access.property);

                Base::Late(LatePlace::ClassField { class, name }).into()
            }
            Form::NullSafeProperty => {
                self.unit.fatal(line, "Can't use nullsafe operator in write context");

                Place::value(Operand::NULL)
            }
            Form::List(_) | Form::Reference(_) | Form::Name(_) | Form::Scope | Form::Late | Form::Parent | Form::Call | Form::Value => {
                Place::value(self.link(expression, Mode::Value))
            }
        }
    }

    fn mark_backing(&self, base: &Place, property: &Operand) {
        let is_own = self.is_receiver(&base.base) && base.links.is_empty() && self.context.property.is_some();
        if is_own && super::constant_text(property) == self.context.property {
            self.context.uses_backing.set(true);
        }
    }

    fn static_name(&mut self, variable: &Variable) -> Operand {
        match variable {
            Variable::Direct(direct) => Operand::text(direct.name.strip_prefix(b"$").unwrap_or(direct.name)),
            Variable::Indirect(indirect) => self.expression(indirect.expression),
            Variable::Nested(nested) => self.variable(nested.variable),
        }
    }

    pub fn selector(&mut self, selector: &ClassLikeMemberSelector) -> Operand {
        self.member(selector, false)
    }

    pub fn member(&mut self, selector: &ClassLikeMemberSelector, is_call: bool) -> Operand {
        match selector {
            ClassLikeMemberSelector::Identifier(identifier) => Operand::text(identifier.value),
            ClassLikeMemberSelector::Variable(variable) => self.variable(variable),
            ClassLikeMemberSelector::Expression(selector) => {
                let value = self.expression(selector.expression);
                if let Operand::Constant(constant) = &value
                    && is_call
                    && !matches!(constant, Constant::Text(_))
                {
                    self.unit.fatal(self.unit.line(selector), "Method name must be a string");
                }

                value
            }
            ClassLikeMemberSelector::Missing(span) => self.unknown("ClassLikeMemberSelector", "a member without a name", Reach::Nothing, self.unit.line(span)),
        }
    }

    pub fn whole_class_reference(&mut self, expression: &Expression) -> ClassReference {
        let outer = self.chain.take();
        let class = match self.class_reference(expression) {
            ClassReference::Value(value) => ClassReference::Value(self.close_chain(value, self.unit.line(expression))),
            class => class,
        };
        self.chain = outer;

        class
    }

    pub fn class_reference(&mut self, expression: &Expression) -> ClassReference {
        match form(expression) {
            Form::Name(identifier) => ClassReference::Named(self.unit.resolved(identifier)),
            Form::Scope => self.relative(Relative::Scope, expression),
            Form::Late => self.relative(Relative::Late, expression),
            Form::Parent => self.relative(Relative::Parent, expression),
            Form::Variable(_)
            | Form::Element(_)
            | Form::Append(_)
            | Form::Property(_)
            | Form::NullSafeProperty
            | Form::StaticProperty(_)
            | Form::List(_)
            | Form::Reference(_)
            | Form::Call
            | Form::Value => {
                self.check_class_value(expression, self.unit.line(expression));

                ClassReference::Value(self.link(expression, Mode::Value))
            }
        }
    }

    fn relative(&self, relative: Relative, expression: &Expression) -> ClassReference {
        if !self.is_constant() {
            self.check_scope(relative.name(), self.unit.line(expression));
        }

        ClassReference::Relative(relative)
    }

    pub fn read(&mut self, expression: &Expression, mode: Mode) -> Operand {
        let outer = self.chain.take();
        let value = self.link(expression, mode);
        let value = self.close_chain(value, self.unit.line(expression));
        self.chain = outer;

        value
    }

    fn close_chain(&mut self, value: Operand, line: Line) -> Operand {
        let Some(Chain { end, result }) = self.chain.take() else { return value };
        self.copy_into(result, value, line);
        self.jump_into(end, line);

        Operand::Register(result)
    }

    pub fn link(&mut self, expression: &Expression, mode: Mode) -> Operand {
        let line = self.unit.line(expression);
        self.check_constant(expression, line);
        let value = match self.linked(expression, mode, line) {
            Some(value) => return value,
            None => self.plain(expression),
        };
        match mode {
            Mode::Value | Mode::Quiet | Mode::Update | Mode::Step | Mode::List | Mode::Exists | Mode::Raw | Mode::Property => value,
            Mode::IsSet | Mode::IsEmpty => self.load(Place::value(value), mode, line),
        }
    }

    fn linked(&mut self, expression: &Expression, mode: Mode, line: Line) -> Option<Operand> {
        let inner = if mode == Mode::Value { Mode::Value } else { Mode::Quiet };
        let place = match form(expression) {
            Form::Variable(variable) => {
                let place = self.variable_place(variable);
                if mode == Mode::Value {
                    return Some(self.value_of(place, line));
                }

                place
            }
            Form::Element(access) => {
                let base = self.source(access.array, inner);
                let index = self.expression(access.index);

                element(base, index)
            }
            Form::Append(_) => {
                self.unit.fatal(line, "Cannot use [] for reading");

                return Some(Operand::NULL);
            }
            Form::Property(access) => {
                let base = self.owner(access.object, inner);
                let property = self.selector(&access.property);
                self.mark_backing(&base, &property);

                base.with(Link::Field(property))
            }
            Form::StaticProperty(_) => self.place(expression),
            Form::NullSafeProperty
            | Form::List(_)
            | Form::Reference(_)
            | Form::Name(_)
            | Form::Scope
            | Form::Late
            | Form::Parent
            | Form::Call
            | Form::Value => return None,
        };

        Some(self.load(place, mode, line))
    }

    fn owner(&mut self, owner: &Expression, mode: Mode) -> Place {
        if self.shape == Shape::Value && !matches!(owner, Expression::Access(Access::ClassConstant(_))) {
            let reason = "a property of a value that is not a case of an enum";

            return Place::value(self.unknown("PropertyAccess", reason, Reach::Nothing, self.unit.line(owner)));
        }

        self.source(owner, mode)
    }

    pub fn null_safe(&mut self, access: &NullSafePropertyAccess, line: Line) -> Operand {
        let base = self.owner(access.object, self.guard);
        let base = self.leave_on_null(base, self.guard, line);
        let property = self.selector(&access.property);

        self.load(Place::value(base).with(Link::Field(property)), self.guard, line)
    }

    pub fn call(&mut self, call: &Call, line: Line) -> Operand {
        match call {
            Call::Function(call) => self.function_call(call),
            Call::Method(call) => {
                let owner = self.link(call.object, Mode::Value);

                self.method_call(owner, &call.method, &call.argument_list, line)
            }
            Call::NullSafeMethod(call) => {
                let owner = self.source(call.object, Mode::Value);
                let owner = self.leave_on_null(owner, Mode::Value, line);

                self.method_call(owner, &call.method, &call.argument_list, line)
            }
            Call::StaticMethod(call) => self.static_call(call),
        }
    }

    fn source(&mut self, expression: &Expression, mode: Mode) -> Place {
        if let Form::Variable(variable) = form(expression) {
            let place = self.variable_place(variable);
            if matches!(place.base, Base::Slot(_) | Base::Late(LatePlace::Globals)) {
                return place;
            }

            return Place::value(self.load(place, mode, self.unit.line(expression)));
        }

        Place::value(self.link(expression, mode))
    }

    fn leave_on_null(&mut self, base: Place, mode: Mode, line: Line) -> Operand {
        let value = match base {
            Place { base: Base::Value(operand), links } if links.is_empty() => operand,
            place => self.load(place, mode, line),
        };
        let (end, result) = match &self.chain {
            Some(chain) => (chain.end, chain.result),
            None => {
                let (end, result) = (self.block(), self.register());
                self.chain = Some(Chain { end, result });

                (end, result)
            }
        };
        let test = self.compute(Operator::IsNull, vec![value.clone()], line);
        let (leave, go_on) = (self.block(), self.block());
        self.branch(test, leave, go_on, line);
        self.start(leave);
        self.copy_into(result, self.absent.clone(), line);
        self.jump(end, line);
        self.start(go_on);

        value
    }

    pub fn guarded_read(&mut self, expression: &Expression, mode: Mode) -> Operand {
        let absent = match mode {
            Mode::IsSet => Operand::bool(false),
            Mode::IsEmpty => Operand::bool(true),
            Mode::Value | Mode::Quiet | Mode::Update | Mode::Step | Mode::List | Mode::Exists | Mode::Raw | Mode::Property => Operand::NULL,
        };
        let guard = if mode == Mode::Value { Mode::Value } else { Mode::Quiet };
        let outer = (std::mem::replace(&mut self.absent, absent), std::mem::replace(&mut self.guard, guard));
        let value = self.read(expression, mode);
        (self.absent, self.guard) = outer;

        value
    }
}

fn element(base: Place, index: Operand) -> Place {
    match base {
        Place { base: Base::Late(LatePlace::Globals), links } if links.is_empty() => Place { base: Base::Late(LatePlace::Global(index)), links },
        base => base.with(Link::Index(index)),
    }
}

pub fn has_null_safe(expression: &Expression) -> bool {
    match plain(expression) {
        Expression::ArrayAccess(access) => has_null_safe(access.array),
        Expression::ArrayAppend(append) => has_null_safe(append.array),
        Expression::Access(Access::Property(access)) => has_null_safe(access.object),
        Expression::Access(Access::StaticProperty(access)) => has_null_safe(access.class),
        Expression::Call(Call::Method(call)) => has_null_safe(call.object),
        Expression::Call(Call::StaticMethod(call)) => has_null_safe(call.class),
        Expression::Access(Access::NullSafeProperty(_)) | Expression::Call(Call::NullSafeMethod(_)) => true,
        _ => false,
    }
}
