use super::super::Builder;
use crate::declaration::Shape;
use mago_syntax::cst::{Access, BinaryOperator, Expression, Literal, PartialApplication, UnaryPrefixOperator};
use twa_ir::graph::Line;

impl Builder<'_, '_> {
    pub fn check_scope(&self, word: &str, line: Line) {
        let is_known = !self.context.is_closure && !self.context.is_trait && (self.context.class.is_some() || self.context.function.is_some());
        if !is_known {
            return;
        }
        if self.context.class.is_none() {
            self.unit.fatal(line, format!("Cannot use \"{word}\" when no class scope is active"));
        } else if word == "parent" && !self.context.has_parent {
            self.unit.fatal(line, "Cannot use \"parent\" when current class scope has no parent");
        }
    }

    pub fn is_constant(&self) -> bool {
        self.shape == Shape::Value
    }

    pub fn check_class_value(&self, expression: &Expression, line: Line) {
        let is_array = matches!(plain(expression), Expression::Array(_) | Expression::LegacyArray(_));
        if is_array || folded(expression).is_some_and(|kind| kind != "string") {
            self.unit.fatal(line, if self.is_constant() { "Class name must be a valid object or a string" } else { "Illegal class name" });
        }
    }

    pub fn check_constant(&self, expression: &Expression, line: Line) {
        if self.is_constant() && !is_allowed(expression) {
            self.unit.fatal(line, "Constant expression contains invalid operations");
        }
    }
}

fn is_allowed(expression: &Expression) -> bool {
    match expression {
        Expression::Binary(binary) => !matches!(binary.operator, BinaryOperator::Instanceof(_)),
        Expression::UnaryPrefix(unary) => {
            matches!(
                unary.operator,
                UnaryPrefixOperator::BitwiseNot(_) | UnaryPrefixOperator::Not(_) | UnaryPrefixOperator::Plus(_) | UnaryPrefixOperator::Negation(_)
            ) || unary.operator.is_cast() && !matches!(unary.operator, UnaryPrefixOperator::VoidCast(..) | UnaryPrefixOperator::UnsetCast(..))
        }
        Expression::Access(access) => !matches!(access, Access::StaticProperty(_)),
        Expression::Closure(closure) => closure.r#static.is_some() && closure.use_clause.is_none(),
        Expression::PartialApplication(partial) => !matches!(partial, PartialApplication::Method(_)),
        Expression::Variable(_)
        | Expression::Call(_)
        | Expression::ArrowFunction(_)
        | Expression::Match(_)
        | Expression::Yield(_)
        | Expression::Construct(_)
        | Expression::Assignment(_)
        | Expression::Clone(_)
        | Expression::Throw(_)
        | Expression::UnaryPostfix(_)
        | Expression::Pipe(_) => false,
        _ => true,
    }
}

pub fn folded(expression: &Expression) -> Option<&'static str> {
    match plain(expression) {
        Expression::Literal(literal) => Some(match literal {
            Literal::String(_) => "string",
            Literal::Integer(_) => "int",
            Literal::Float(_) => "float",
            Literal::True(_) => "true",
            Literal::False(_) => "false",
            Literal::Null(_) => "null",
        }),
        Expression::UnaryPrefix(unary) if matches!(unary.operator, UnaryPrefixOperator::Plus(_) | UnaryPrefixOperator::Negation(_)) => {
            folded(unary.operand).filter(|kind| ["int", "float"].contains(kind))
        }
        Expression::Binary(binary) => {
            let is_whole = matches!(binary.operator, BinaryOperator::Addition(_) | BinaryOperator::Subtraction(_) | BinaryOperator::Multiplication(_));

            (is_whole && folded(binary.lhs) == Some("int") && folded(binary.rhs) == Some("int")).then_some("int")
        }
        _ => None,
    }
}

pub fn plain<'e, 'a>(expression: &'e Expression<'a>) -> &'e Expression<'a> {
    match expression {
        Expression::Parenthesized(inner) => plain(inner.expression),
        other => other,
    }
}
