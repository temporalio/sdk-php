use super::names::field;
use super::tests::{is_and, is_or};
use super::{ANY_CODE, NO_SYNTAX, REFERENCE, Reader, THE_END};
use crate::flow::{Action, Element, Name, Value, Yield as Yielded};
use mago_span::HasSpan;
use mago_syntax::cst::{
    Access, ArgumentList, ArrayElement, Binary, BinaryOperator, ClassLikeConstantSelector,
    ClassLikeMemberSelector, CompositeString, Construct, Expression, StringPart, UnaryPrefix,
    UnaryPrefixOperator, Variable, Yield,
};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn link(&mut self, expression: &'arena Expression<'arena>) -> Value {
        match expression {
            Expression::Parenthesized(inner) => self.value(inner.expression),
            Expression::Call(call) => self.call(call),
            Expression::Instantiation(new) => self.create(new),
            Expression::AnonymousClass(class) => self.create_anonymous(class),
            Expression::PartialApplication(partial) => self.partial(partial),
            Expression::Pipe(pipe) => self.pipe(pipe),
            Expression::Yield(value) => self.yielded(value),
            Expression::Assignment(assignment) => self.assignment(assignment),
            Expression::Conditional(choice) => self.conditional(choice),
            Expression::Match(choice) => self.choice_of_arms(choice),
            Expression::Binary(binary) => self.binary(expression, binary),
            Expression::UnaryPrefix(unary) => self.prefix(unary),
            Expression::UnaryPostfix(unary) => self.count(unary.operand),
            Expression::Throw(throw) => {
                self.throw(throw);
                Value::Plain
            }
            Expression::Variable(variable) => self.variable(variable),
            Expression::Access(access) => self.access(access),
            Expression::ArrayAccess(access) => {
                let list = self.link(access.array);
                self.value(access.index);
                self.calls_at(access.array);
                list.item()
            }
            Expression::ArrayAppend(append) => self.value(append.array).item(),
            Expression::Array(array) => self.list(array.elements.iter()),
            Expression::LegacyArray(array) => self.list(array.elements.iter()),
            Expression::List(list) => self.list(list.elements.iter()),
            Expression::Closure(_) | Expression::ArrowFunction(_) => {
                let function = self.body.classes.functions.at(expression.span());
                function.map_or(Value::NotKnown, |function| Value::Function(vec![function]))
            }
            Expression::Construct(construct) => self.construct(construct),
            Expression::CompositeString(text) => self.text(text),
            Expression::Clone(clone) => {
                self.value(clone.object);
                Value::NotKnown
            }
            Expression::Literal(_)
            | Expression::MagicConstant(_)
            | Expression::ConstantAccess(_)
            | Expression::Identifier(_)
            | Expression::Self_(_)
            | Expression::Static(_)
            | Expression::Parent(_) => Value::Plain,
            expression => {
                self.step(expression, Action::NotKnown(NO_SYNTAX));
                Value::NotKnown
            }
        }
    }

    fn yielded(&mut self, value: &'arena Yield<'arena>) -> Value {
        let (given, is_from) = match value {
            Yield::Value(value) => {
                let value = value.value.map(|value| self.value(value));
                (value.unwrap_or(Value::Plain), false)
            }
            Yield::Pair(pair) => {
                self.value(pair.key);
                (self.value(pair.value), false)
            }
            Yield::From(from) => (self.value(from.iterator), true),
        };
        let number = self.yields;
        self.yields += 1;
        let step = Yielded {
            number,
            value: given,
            is_from,
        };
        self.step(value, Action::Yield(step));
        Value::Yield(number)
    }

    fn binary(
        &mut self,
        expression: &'arena Expression<'arena>,
        binary: &'arena Binary<'arena>,
    ) -> Value {
        match &binary.operator {
            BinaryOperator::NullCoalesce(_) => self.coalesce(binary),
            operator if is_and(operator) || is_or(operator) => self.logic(binary),
            operator => {
                let left = self.value(binary.lhs);
                let right = self.value(binary.rhs);
                if matches!(operator, BinaryOperator::Addition(_)) {
                    self.sum(self.body.kind(expression), left, right)
                } else {
                    Value::Plain
                }
            }
        }
    }

    fn prefix(&mut self, unary: &'arena UnaryPrefix<'arena>) -> Value {
        match unary.operator {
            UnaryPrefixOperator::PreIncrement(_) | UnaryPrefixOperator::PreDecrement(_) => {
                self.count(unary.operand)
            }
            UnaryPrefixOperator::Reference(_) => {
                self.value(unary.operand);
                self.step(unary, Action::NotKnown(REFERENCE));
                Value::NotKnown
            }
            UnaryPrefixOperator::ErrorControl(_)
            | UnaryPrefixOperator::ArrayCast(..)
            | UnaryPrefixOperator::ObjectCast(..) => self.value(unary.operand),
            _ => {
                self.value(unary.operand);
                Value::Plain
            }
        }
    }

    fn count(&mut self, operand: &'arena Expression<'arena>) -> Value {
        let target = self.target(operand);
        self.write(target, Value::Plain);
        Value::Plain
    }

    pub(super) fn variable(&mut self, variable: &'arena Variable<'arena>) -> Value {
        match variable {
            Variable::Direct(direct) => {
                Value::Name(Name::Local(super::functions::without_a_dollar(direct.name)))
            }
            Variable::Indirect(indirect) => {
                self.value(indirect.expression);
                Value::NotKnown
            }
            Variable::Nested(nested) => {
                self.variable(nested.variable);
                Value::NotKnown
            }
        }
    }

    fn access(&mut self, access: &'arena Access<'arena>) -> Value {
        match access {
            Access::Property(access) => self.property(access.object, &access.property, false),
            Access::NullSafeProperty(access) => {
                self.property(access.object, &access.property, true)
            }
            Access::StaticProperty(access) => {
                self.class(access.class);
                let name = self.static_name(access);
                name.map_or(Value::NotKnown, Value::Name)
            }
            Access::ClassConstant(access) => {
                self.class(access.class);
                if let ClassLikeConstantSelector::Expression(selector) = &access.constant {
                    self.value(selector.expression);
                }
                Value::Plain
            }
        }
    }

    fn property(
        &mut self,
        object: &'arena Expression<'arena>,
        selector: &'arena ClassLikeMemberSelector<'arena>,
        is_null_safe: bool,
    ) -> Value {
        let value = self.object(object);
        if is_null_safe {
            self.go_on_with(object);
        }
        self.selector(selector);
        self.calls_at(selector);
        match field(object, selector) {
            Some(name) => Value::Name(name),
            None if super::names::is_this(object) => Value::NotKnown,
            None => value.item(),
        }
    }

    fn list(&mut self, elements: impl Iterator<Item = &'arena ArrayElement<'arena>>) -> Value {
        let mut items = vec![];
        for element in elements {
            items.push(match element {
                ArrayElement::KeyValue(pair) => {
                    self.value(pair.key);
                    Element::One(self.value(pair.value))
                }
                ArrayElement::Value(element) => Element::One(self.value(element.value)),
                ArrayElement::Variadic(element) => Element::Each(self.value(element.value)),
                ArrayElement::Missing(_) => continue,
            });
        }
        items.retain(|item| *item != Element::One(Value::Plain));
        Value::List(items)
    }

    fn text(&mut self, text: &'arena CompositeString<'arena>) -> Value {
        let parts = match text {
            CompositeString::ShellExecute(text) => &text.parts,
            CompositeString::Interpolated(text) => &text.parts,
            CompositeString::Document(text) => &text.parts,
        };
        for part in parts.iter() {
            match part {
                StringPart::Expression(expression) => self.value(expression),
                StringPart::BracedExpression(part) => self.value(part.expression),
                StringPart::Literal(_) => continue,
            };
        }
        Value::Plain
    }

    fn construct(&mut self, construct: &'arena Construct<'arena>) -> Value {
        match construct {
            Construct::Isset(isset) => {
                for value in isset.values.iter() {
                    self.value(value);
                }
                Value::Plain
            }
            Construct::Empty(empty) => {
                self.value(empty.value);
                Value::Plain
            }
            Construct::Print(print) => {
                self.value(print.value);
                Value::Plain
            }
            Construct::Eval(eval) => {
                self.value(eval.value);
                self.step(eval, Action::NotKnown(ANY_CODE));
                Value::NotKnown
            }
            Construct::Include(include) => self.include(include.value),
            Construct::IncludeOnce(include) => self.include(include.value),
            Construct::Require(include) => self.include(include.value),
            Construct::RequireOnce(include) => self.include(include.value),
            Construct::Exit(exit) => self.end(exit, exit.arguments.as_ref()),
            Construct::Die(die) => self.end(die, die.arguments.as_ref()),
        }
    }

    fn include(&mut self, file: &'arena Expression<'arena>) -> Value {
        self.value(file);
        Value::NotKnown
    }

    fn end(&mut self, end: &impl HasSpan, list: Option<&'arena ArgumentList<'arena>>) -> Value {
        for argument in list.into_iter().flat_map(|list| list.arguments.iter()) {
            self.value(argument.value());
        }
        self.calls_at(end);
        self.step(end, Action::NotKnown(THE_END));
        Value::Plain
    }
}
