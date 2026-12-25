use super::body::Body;
use super::classes::{Answer, CLASS_FALLBACK, any_answer};
use super::reason::{ANY_CALLABLE, ANY_CLASS, MIXED, NO_CLASS, NO_FUNCTION, NO_TYPE};
use super::types::{atoms, is_closure, literal_texts, pair};
use crate::graph::Target;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::cast::can_atomic_be_callable;
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_syntax::cst::{BinaryOperator, Expression};
use mago_word::{Word, empty_word, word};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn value(&self, expression: &'arena Expression<'arena>) -> Target {
        match expression.unparenthesized() {
            Expression::Closure(closure) => Target::function(self.closure(closure.span())),
            Expression::ArrowFunction(closure) => Target::function(self.closure(closure.span())),
            Expression::PartialApplication(partial) => self.partial(partial),
            Expression::Assignment(assignment) => self.value(assignment.rhs),
            Expression::Conditional(conditional) => {
                let then = conditional.then.unwrap_or(conditional.condition);
                self.value(then).join(self.value(conditional.r#else))
            }
            Expression::Binary(binary)
                if matches!(binary.operator, BinaryOperator::NullCoalesce(_)) =>
            {
                self.value(binary.lhs).join(self.value(binary.rhs))
            }
            expression => self.typed_value(expression),
        }
    }

    fn typed_value(&self, expression: &'arena Expression<'arena>) -> Target {
        let value = self
            .kind(expression)
            .map_or(Target::unknown(NO_TYPE), |kind| self.value_of_type(kind));
        match self.scope().parameter(expression) {
            Some(parameter) if value.unknown.is_some() => Target {
                unknown: None,
                nothing: false,
                ..value
            }
            .join(Target::parameter(parameter)),
            _ => value,
        }
    }

    fn value_of_type(&self, kind: &TUnion) -> Target {
        atoms(kind)
            .into_iter()
            .map(|atomic| self.value_of(atomic))
            .fold(Target::default(), Target::join)
    }

    pub(super) fn value_of(&self, atomic: &TAtomic) -> Target {
        match atomic {
            TAtomic::Callable(callable) => {
                let signature = callable
                    .get_signature()
                    .and_then(|signature| signature.invocation_target());
                match callable.get_alias().copied().or(signature) {
                    Some(function) => self.identified(function),
                    None => Target::unknown(ANY_CALLABLE),
                }
            }
            TAtomic::Mixed(_) => Target::unknown(MIXED),
            atomic if is_closure(atomic) => Target::unknown(ANY_CALLABLE),
            TAtomic::Scalar(TScalar::String(text)) => match text.get_known_literal_value() {
                Some(name) => self
                    .classes
                    .text(name)
                    .unwrap_or_else(|_| Target::nothing()),
                None => Target::unknown(ANY_CALLABLE),
            },
            TAtomic::Object(object) if object.get_name().is_some() => self
                .method_of(atomic, word("__invoke"))
                .unwrap_or_else(|_| Target::nothing()),
            atomic => match pair(atomic).and_then(|(owner, method)| self.pair_value(owner, method))
            {
                Some(value) => value,
                None if can_atomic_be_callable(atomic, self.classes.codebase) => {
                    Target::unknown(ANY_CALLABLE)
                }
                None => Target::nothing(),
            },
        }
    }

    fn pair_value(&self, owner: &TUnion, method: &TUnion) -> Option<Target> {
        let methods = literal_texts(method)?;
        let owners = atoms(owner);
        let answers = methods.iter().flat_map(|name| {
            owners
                .iter()
                .map(|owner| self.method_of_owner(owner, *name))
        });
        any_answer(answers).ok()
    }

    fn method_of_owner(&self, owner: &TAtomic, name: Word) -> Answer {
        let class = match owner {
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value })) => {
                value.as_bytes()
            }
            TAtomic::Scalar(TScalar::String(text)) => match text.get_known_literal_value() {
                Some(class) => class,
                None => return Ok(Target::unknown(ANY_CLASS)),
            },
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => return Ok(Target::unknown(ANY_CLASS)),
            owner => return self.method_of(owner, name),
        };
        self.classes
            .find(class)
            .ok_or(NO_CLASS)
            .and_then(|class| self.classes.exactly(class, name, CLASS_FALLBACK))
    }

    fn identified(&self, function: FunctionLikeIdentifier) -> Target {
        let found = match function {
            FunctionLikeIdentifier::Function(name) => {
                self.classes.function(name.as_bytes()).map(Target::function)
            }
            FunctionLikeIdentifier::Closure(name) => self
                .classes
                .functions
                .by_name(&(empty_word(), name))
                .map(Target::function),
            FunctionLikeIdentifier::Method(class, name) => {
                let Some(class) = self.classes.find(class.as_bytes()) else {
                    return Target::unknown(NO_CLASS);
                };
                let name = word(name.as_bytes().to_ascii_lowercase());
                return self
                    .classes
                    .named(class, name)
                    .unwrap_or_else(Target::unknown);
            }
        };
        found.unwrap_or(Target::unknown(NO_FUNCTION))
    }
}
