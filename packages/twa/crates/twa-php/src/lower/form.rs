use mago_syntax::cst::{
    Access, Array, ArrayAccess, ArrayAppend, ArrayElement, Expression, Identifier, LegacyArray, List, PropertyAccess, StaticPropertyAccess, UnaryPrefix,
    UnaryPrefixOperator, Variable,
};

pub enum Form<'e, 'a> {
    Variable(&'e Variable<'a>),
    Element(&'e ArrayAccess<'a>),
    Append(&'e ArrayAppend<'a>),
    Property(&'e PropertyAccess<'a>),
    NullSafeProperty,
    StaticProperty(&'e StaticPropertyAccess<'a>),
    List(&'e [ArrayElement<'a>]),
    Reference(&'e Expression<'a>),
    Name(&'e Identifier<'a>),
    Scope,
    Late,
    Parent,
    Call,
    Value,
}

pub fn form<'e, 'a>(expression: &'e Expression<'a>) -> Form<'e, 'a> {
    match expression {
        Expression::Parenthesized(inner) => form(inner.expression),
        Expression::Variable(variable) => Form::Variable(variable),
        Expression::ArrayAccess(access) => Form::Element(access),
        Expression::ArrayAppend(append) => Form::Append(append),
        Expression::Access(access) => match access {
            Access::Property(access) => Form::Property(access),
            Access::NullSafeProperty(_) => Form::NullSafeProperty,
            Access::StaticProperty(access) => Form::StaticProperty(access),
            Access::ClassConstant(_) => Form::Value,
        },
        Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. }) | Expression::List(List { elements, .. }) => {
            Form::List(elements.as_slice())
        }
        Expression::UnaryPrefix(unary) => prefix(unary),
        Expression::Identifier(identifier) => Form::Name(identifier),
        Expression::ConstantAccess(access) => Form::Name(&access.name),
        Expression::Self_(_) => Form::Scope,
        Expression::Static(_) => Form::Late,
        Expression::Parent(_) => Form::Parent,
        Expression::Call(_) => Form::Call,
        Expression::Binary(_)
        | Expression::UnaryPostfix(_)
        | Expression::Literal(_)
        | Expression::CompositeString(_)
        | Expression::Assignment(_)
        | Expression::Conditional(_)
        | Expression::AnonymousClass(_)
        | Expression::Closure(_)
        | Expression::ArrowFunction(_)
        | Expression::Match(_)
        | Expression::Yield(_)
        | Expression::Construct(_)
        | Expression::Throw(_)
        | Expression::Clone(_)
        | Expression::PartialApplication(_)
        | Expression::Instantiation(_)
        | Expression::MagicConstant(_)
        | Expression::Pipe(_)
        | Expression::Error(_) => Form::Value,
        _ => Form::Value,
    }
}

fn prefix<'e, 'a>(unary: &'e UnaryPrefix<'a>) -> Form<'e, 'a> {
    match unary.operator {
        UnaryPrefixOperator::Reference(_) => Form::Reference(unary.operand),
        UnaryPrefixOperator::ErrorControl(_)
        | UnaryPrefixOperator::ArrayCast(..)
        | UnaryPrefixOperator::BoolCast(..)
        | UnaryPrefixOperator::BooleanCast(..)
        | UnaryPrefixOperator::DoubleCast(..)
        | UnaryPrefixOperator::RealCast(..)
        | UnaryPrefixOperator::FloatCast(..)
        | UnaryPrefixOperator::IntCast(..)
        | UnaryPrefixOperator::IntegerCast(..)
        | UnaryPrefixOperator::ObjectCast(..)
        | UnaryPrefixOperator::UnsetCast(..)
        | UnaryPrefixOperator::StringCast(..)
        | UnaryPrefixOperator::BinaryCast(..)
        | UnaryPrefixOperator::VoidCast(..)
        | UnaryPrefixOperator::BitwiseNot(_)
        | UnaryPrefixOperator::Not(_)
        | UnaryPrefixOperator::PreIncrement(_)
        | UnaryPrefixOperator::PreDecrement(_)
        | UnaryPrefixOperator::Plus(_)
        | UnaryPrefixOperator::Negation(_) => Form::Value,
    }
}
