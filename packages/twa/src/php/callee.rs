use super::body::Body;
use super::classes::{Answer, CLASS_FALLBACK, OBJECT_FALLBACK, any_answer};
use super::owner::Owner;
use super::reason::{ANY_METHOD, ANY_OBJECT, MIXED, NO_CLASS, NO_FUNCTION, NO_TYPE, NOT_AN_OBJECT};
use super::types::{atoms, is_closure, literal_texts};
use crate::graph::{Reason, Target};
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::reference::TReference;
use mago_span::HasSpan;
use mago_syntax::cst::{
    AnonymousClass, Call, ClassLikeMemberSelector, Expression, Instantiation, PartialApplication,
};
use mago_word::{Word, ascii_lowercase_word};

const CALLS_OF_A_CLOSURE: [&str; 2] = ["__invoke", "call"];

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn call(&mut self, call: &'arena Call<'arena>) {
        let (at, target) = match call {
            Call::Function(call) => (call.function.span(), self.function(call.function)),
            Call::Method(call) => (call.method.span(), self.method(call.object, &call.method)),
            Call::NullSafeMethod(call) => {
                (call.method.span(), self.method(call.object, &call.method))
            }
            Call::StaticMethod(call) => (
                call.method.span(),
                self.static_method(call.class, &call.method),
            ),
        };
        let arguments = self.arguments(&target, call.get_argument_list());
        self.record(at, target, arguments);
    }

    pub(super) fn partial(&self, partial: &'arena PartialApplication<'arena>) -> Target {
        match partial {
            PartialApplication::Function(partial) => self.function(partial.function),
            PartialApplication::Method(partial) => self.method(partial.object, &partial.method),
            PartialApplication::StaticMethod(partial) => {
                self.static_method(partial.class, &partial.method)
            }
        }
    }

    pub(super) fn create(&mut self, new: &'arena Instantiation<'arena>) {
        let answers = self.owners(new.class).into_iter().map(|owner| match owner {
            Ok(Owner::Exactly(class)) => Ok(self.classes.constructor(class)),
            Ok(Owner::AnyOf(class)) => Ok(self.classes.any_constructor(class)),
            Err(reason) => Ok(Target::unknown(reason)),
        });
        let target = any_answer(answers).unwrap_or_else(Target::unknown);
        let arguments = new
            .argument_list
            .as_ref()
            .map_or(vec![], |list| self.arguments(&target, list));
        self.record(new.new.span(), target, arguments);
    }

    pub(super) fn create_anonymous(&mut self, class: &'arena AnonymousClass<'arena>, name: Word) {
        let found = self.classes.find(name.as_bytes());
        let target = found.map_or(Target::unknown(NO_CLASS), |class| {
            self.classes.constructor(class)
        });
        let arguments = class.argument_list.iter();
        let arguments = arguments
            .flat_map(|list| self.arguments_of_anonymous(&target, list))
            .collect();
        self.record(class.new.span(), target, arguments);
    }

    pub(super) fn method_of(&self, atomic: &TAtomic, name: Word) -> Answer {
        let object = match atomic {
            TAtomic::Object(object) => object,
            TAtomic::Callable(callable) if callable.is_closure() => {
                return self.method_of_class(b"Closure", name);
            }
            TAtomic::Mixed(_) => return Ok(Target::unknown(MIXED)),
            TAtomic::Reference(TReference::Symbol { .. }) => return Ok(Target::unknown(NO_CLASS)),
            _ => return Err(NOT_AN_OBJECT),
        };
        let parts =
            std::iter::once(atomic).chain(object.get_intersection_types().into_iter().flatten());
        let answers: Vec<_> = parts.map(|part| self.method_of_part(part, name)).collect();
        let targets = answers.iter().flatten().cloned();
        let known = targets.filter(|target| target.unknown.is_none());
        match known.reduce(of_both) {
            Some(target) => Ok(target),
            None => any_answer(answers),
        }
    }

    fn method_of_part(&self, part: &TAtomic, name: Word) -> Answer {
        match part {
            TAtomic::Object(object) => match object.get_name() {
                Some(class) => self.method_of_class(class.as_bytes(), name),
                None => Ok(Target::unknown(ANY_OBJECT)),
            },
            TAtomic::Reference(_) => Ok(Target::unknown(NO_CLASS)),
            _ => Err(NOT_AN_OBJECT),
        }
    }

    fn method_of_class(&self, class: &[u8], name: Word) -> Answer {
        let Some(class) = self.classes.find(class) else {
            return Ok(Target::unknown(NO_CLASS));
        };
        if let Some(around) = self.class()
            && (class.name == around.name || class.all_parent_classes.contains(&around.name))
            && let Some(method) = self.classes.private_of(around, name)
        {
            return Ok(Target::function(method));
        }
        self.classes.any_of(class, name, OBJECT_FALLBACK)
    }

    fn function(&self, function: &'arena Expression<'arena>) -> Target {
        let Expression::Identifier(name) = function.unparenthesized() else {
            return self.called_value(function);
        };
        let is_global = name.is_local() && !self.names.is_imported(name);
        let found = self.classes.function(self.names.get(name));
        let found = found.or_else(|| is_global.then(|| self.classes.function(name.value()))?);
        found.map_or(Target::unknown(NO_FUNCTION), Target::function)
    }

    fn method(
        &self,
        object: &'arena Expression<'arena>,
        selector: &ClassLikeMemberSelector<'arena>,
    ) -> Target {
        let Some(names) = self.method_names(selector) else {
            return Target::unknown(ANY_METHOD);
        };
        let Some(kind) = self.kind(object) else {
            return Target::unknown(NO_TYPE);
        };
        let atoms = atoms(kind);
        let calls_a_closure = names
            .iter()
            .all(|name| CALLS_OF_A_CLOSURE.contains(&&*name.to_string()));
        if calls_a_closure
            && atoms
                .iter()
                .all(|atomic| is_closure(atomic) || atomic.is_null())
        {
            return self.called_value(object);
        }
        let answers = atoms
            .iter()
            .flat_map(|atomic| names.iter().map(|name| self.method_of(atomic, *name)));
        any_answer(answers).unwrap_or_else(Target::unknown)
    }

    fn static_method(
        &self,
        class: &'arena Expression<'arena>,
        selector: &ClassLikeMemberSelector<'arena>,
    ) -> Target {
        let Some(names) = self.method_names(selector) else {
            return Target::unknown(ANY_METHOD);
        };
        let keeps_the_object = matches!(
            class.unparenthesized(),
            Expression::Parent(_) | Expression::Self_(_) | Expression::Static(_)
        );
        let answer = |owner: &Result<Owner<'c>, Reason>, name: Word| match owner {
            Ok(Owner::Exactly(class)) => {
                let has_fallback = self
                    .classes
                    .codebase
                    .method_exists(class.name.as_bytes(), CLASS_FALLBACK.as_bytes());
                let fallback = if keeps_the_object && !has_fallback {
                    OBJECT_FALLBACK
                } else {
                    CLASS_FALLBACK
                };
                self.classes.exactly(class, name, fallback)
            }
            Ok(Owner::AnyOf(class)) => self.classes.any_of(class, name, CLASS_FALLBACK),
            Err(reason) => Ok(Target::unknown(reason)),
        };
        let owners = self.owners(class);
        let answers = owners
            .iter()
            .flat_map(|owner| names.iter().map(move |name| (owner, *name)));
        any_answer(answers.map(|(owner, name)| answer(owner, name))).unwrap_or_else(Target::unknown)
    }

    fn method_names(&self, selector: &ClassLikeMemberSelector<'arena>) -> Option<Vec<Word>> {
        match selector {
            ClassLikeMemberSelector::Identifier(name) => {
                Some(vec![ascii_lowercase_word(name.value)])
            }
            ClassLikeMemberSelector::Variable(variable) => literal_texts(self.kind_of(variable)?),
            ClassLikeMemberSelector::Expression(selector) => {
                literal_texts(self.kind(selector.expression)?)
            }
            ClassLikeMemberSelector::Missing(_) => None,
        }
    }
}

fn of_both(left: Target, right: Target) -> Target {
    let functions = left.functions.iter().copied();
    let common: Vec<_> = functions
        .filter(|function| right.functions.contains(function))
        .collect();
    if common.is_empty() {
        left.join(right)
    } else {
        Target::functions(common)
    }
}
