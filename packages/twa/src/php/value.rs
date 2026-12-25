use super::body::Body;
use super::callees::{Callee, Callees};
use super::classes::{Answer, CLASS_FALLBACK, any_answer};
use super::reason::{ANY_CALLABLE, ANY_CLASS, MIXED, NO_CLASS, NO_FUNCTION, NO_TYPE};
use super::types::{atoms, is_closure, literal_texts, pair};
use crate::graph::FunctionId;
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
    pub(super) fn value(&self, expression: &'arena Expression<'arena>) -> Callees {
        match expression.unparenthesized() {
            Expression::Closure(closure) => {
                Callee::ForClassOfCaller(self.closure(closure.span())).into()
            }
            Expression::ArrowFunction(closure) => {
                Callee::ForClassOfCaller(self.closure(closure.span())).into()
            }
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

    fn typed_value(&self, expression: &'arena Expression<'arena>) -> Callees {
        let value = self
            .kind(expression)
            .map_or(Callees::unknown(NO_TYPE), |kind| self.value_of_type(kind));
        match self.scope().parameter(expression) {
            Some(parameter) if value.unknown.is_some() => Callees {
                unknown: None,
                nothing: false,
                ..value
            }
            .join(Callees::parameter(parameter)),
            _ => value,
        }
    }

    fn value_of_type(&self, kind: &TUnion) -> Callees {
        atoms(kind)
            .into_iter()
            .map(|atomic| self.value_of(atomic))
            .fold(Callees::default(), Callees::join)
    }

    pub(super) fn value_of(&self, atomic: &TAtomic) -> Callees {
        match atomic {
            TAtomic::Callable(callable) => {
                let signature = callable
                    .get_signature()
                    .and_then(|signature| signature.invocation_target());
                match callable.get_alias().copied().or(signature) {
                    Some(function) => self.identified(function),
                    None => Callees::unknown(ANY_CALLABLE),
                }
            }
            TAtomic::Mixed(_) => Callees::unknown(MIXED),
            atomic if is_closure(atomic) => Callees::unknown(ANY_CALLABLE),
            TAtomic::Scalar(TScalar::String(text)) => match text.get_known_literal_value() {
                Some(name) => self
                    .classes
                    .text(name)
                    .unwrap_or_else(|_| Callees::nothing()),
                None => Callees::unknown(ANY_CALLABLE),
            },
            TAtomic::Object(object) if object.get_name().is_some() => self
                .method_of(atomic, word("__invoke"))
                .unwrap_or_else(|_| Callees::nothing()),
            atomic => match pair(atomic).and_then(|(owner, method)| self.pair_value(owner, method))
            {
                Some(value) => value,
                None if can_atomic_be_callable(atomic, self.classes.codebase) => {
                    Callees::unknown(ANY_CALLABLE)
                }
                None => Callees::nothing(),
            },
        }
    }

    fn pair_value(&self, owner: &TUnion, method: &TUnion) -> Option<Callees> {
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
                None => return Ok(Callees::unknown(ANY_CLASS)),
            },
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => return Ok(Callees::unknown(ANY_CLASS)),
            owner => return self.method_of(owner, name),
        };
        self.classes
            .find(class)
            .ok_or(NO_CLASS)
            .and_then(|class| self.classes.exactly(class, name, CLASS_FALLBACK))
    }

    fn identified(&self, function: FunctionLikeIdentifier) -> Callees {
        let found = match function {
            FunctionLikeIdentifier::Function(name) => self
                .classes
                .function(name.as_bytes())
                .map(Callee::ForAnyClass),
            FunctionLikeIdentifier::Closure(name) => self
                .classes
                .functions
                .by_name(&(empty_word(), name))
                .map(|closure| self.identified_closure(closure)),
            FunctionLikeIdentifier::Method(class, name) => {
                let Some(class) = self.classes.find(class.as_bytes()) else {
                    return Callees::unknown(NO_CLASS);
                };
                let name = word(name.as_bytes().to_ascii_lowercase());
                return self
                    .classes
                    .named(class, name)
                    .unwrap_or_else(Callees::unknown);
            }
        };
        found.map_or(Callees::unknown(NO_FUNCTION), Callees::from)
    }

    fn identified_closure(&self, closure: FunctionId) -> Callee {
        let functions = self.classes.functions;
        if functions.outermost(closure) == functions.outermost(self.scope().function) {
            Callee::ForClassOfCaller(closure)
        } else {
            Callee::ForAnyClass(closure)
        }
    }
}
