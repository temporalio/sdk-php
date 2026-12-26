use super::body::Body;
use super::callees::{Callee, Callees, Member};
use super::classes::{Answer, CLASS_FALLBACK, OBJECT_FALLBACK, any_answer};
use super::owner::Owner;
use super::reason::{ANY_METHOD, ANY_OBJECT, MIXED, NO_CLASS, NO_TYPE, NOT_AN_OBJECT};
use super::types::{atoms, is_closure, literal_texts};
use crate::graph::Reason;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::reference::TReference;
use mago_syntax::cst::{Call, ClassLikeMemberSelector, Expression};
use mago_word::{Word, ascii_lowercase_word};

const CALL_WITH_AN_OBJECT: &str = "call";
const CALLS_OF_A_CLOSURE: [&str; 2] = ["__invoke", CALL_WITH_AN_OBJECT];

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn method(
        &self,
        object: &'arena Expression<'arena>,
        selector: &ClassLikeMemberSelector<'arena>,
    ) -> Callees {
        let Some(names) = self.method_names(selector) else {
            return Callees::unknown(ANY_METHOD);
        };
        if self.is_a_clean_object(object) {
            return Callees::nothing();
        }
        if let Expression::Instantiation(new) = object.unparenthesized()
            && let [Ok(Owner::Exactly(class))] = self.owners(new.class).as_slice()
        {
            let answers = names
                .iter()
                .map(|name| self.method_of_known(class, *name, true));
            return any_answer(answers).unwrap_or_else(Callees::unknown);
        }
        let Some(kind) = self.kind(object) else {
            return Callees::unknown(NO_TYPE);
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
        let target = any_answer(answers).unwrap_or_else(Callees::unknown);
        match names.as_slice() {
            [name] => {
                let owner = self.object_of_caller(object, &atoms);
                self.of_caller(owner, Member::Method(*name), target)
            }
            _ => target,
        }
    }

    pub(super) fn gives_an_object_first(
        &self,
        call: &'arena Call<'arena>,
        target: &Callees,
    ) -> bool {
        let selector = match call {
            Call::Method(call) => &call.method,
            Call::NullSafeMethod(call) => &call.method,
            Call::Function(_) | Call::StaticMethod(_) => return false,
        };
        let is_with_an_object = matches!(
            selector,
            ClassLikeMemberSelector::Identifier(name)
                if name.value.eq_ignore_ascii_case(CALL_WITH_AN_OBJECT.as_bytes())
        );
        let functions = self.classes.functions;
        let called = target.first();
        let called = called.and_then(|function| functions.name_of(function));
        let first = call.get_argument_list().arguments.first();
        is_with_an_object
            && called.is_some_and(|(_, name)| name.as_bytes() != CALL_WITH_AN_OBJECT.as_bytes())
            && first.is_some_and(|argument| !argument.is_unpacked())
    }

    pub(super) fn static_method(
        &self,
        class: &'arena Expression<'arena>,
        selector: &ClassLikeMemberSelector<'arena>,
    ) -> Callees {
        let Some(names) = self.method_names(selector) else {
            return Callees::unknown(ANY_METHOD);
        };
        let keeps_the_object = matches!(
            class.unparenthesized(),
            Expression::Parent(_) | Expression::Self_(_) | Expression::Static(_)
        );
        let answer = |owner: &Result<Owner<'c>, Reason>, name: Word| match owner {
            Ok(Owner::Exactly(class)) => self.method_by_name(class, name, keeps_the_object),
            Ok(Owner::AnyOf(class)) => self.classes.any_of(class, name, CLASS_FALLBACK),
            Err(reason) => Ok(Callees::unknown(reason)),
        };
        let owners = self.owners(class);
        let answers = owners
            .iter()
            .flat_map(|owner| names.iter().map(move |name| (owner, *name)));
        let target = any_answer(answers.map(|(owner, name)| answer(owner, name)))
            .unwrap_or_else(Callees::unknown);
        match names.as_slice() {
            [name] => self.of_caller(
                self.owner_of_caller(class),
                Member::StaticMethod(*name),
                target,
            ),
            _ => target,
        }
    }

    fn method_by_name(
        &self,
        class: &ClassLikeMetadata,
        name: Word,
        keeps_the_object: bool,
    ) -> Answer {
        let fallback = if keeps_the_object {
            self.classes.static_fallback(class)
        } else {
            CLASS_FALLBACK
        };
        let Some(method) = self.classes.method_or_fallback(class, name, fallback) else {
            return self.classes.absent(class, name);
        };
        if keeps_the_object || !self.classes.is_static(method) {
            Ok(self.for_class_of_caller(method).into())
        } else {
            Ok(Callee::ForClass(method, class.name).into())
        }
    }

    pub(super) fn method_of(&self, atomic: &TAtomic, name: Word) -> Answer {
        let object = match atomic {
            TAtomic::Object(object) => object,
            TAtomic::Callable(callable) if callable.is_closure() => {
                return self.method_of_class(b"Closure", name);
            }
            TAtomic::Mixed(_) => return Ok(Callees::unknown(MIXED)),
            TAtomic::Reference(TReference::Symbol { .. }) => return Ok(Callees::unknown(NO_CLASS)),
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
                Some(class) if self.runs_elsewhere(object, class) => Ok(Callees::nothing()),
                Some(class) => self.method_of_class(class.as_bytes(), name),
                None => Ok(Callees::unknown(ANY_OBJECT)),
            },
            TAtomic::Reference(_) => Ok(Callees::unknown(NO_CLASS)),
            _ => Err(NOT_AN_OBJECT),
        }
    }

    fn runs_elsewhere(&self, object: &TObject, class: Word) -> bool {
        let is_this = matches!(object, TObject::Named(object) if object.is_this());
        let class = self.classes.find(class.as_bytes());
        !is_this && class.is_some_and(self.classes.borders.runs_elsewhere)
    }

    fn method_of_class(&self, class: &[u8], name: Word) -> Answer {
        let Some(class) = self.classes.find(class) else {
            return Ok(Callees::unknown(NO_CLASS));
        };
        self.method_of_known(class, name, self.classes.is_exact(class))
    }

    pub(super) fn method_of_known(
        &self,
        class: &'c ClassLikeMetadata,
        name: Word,
        is_exact: bool,
    ) -> Answer {
        let around = self.class().filter(|around| {
            class.name == around.name || class.all_parent_classes.contains(&around.name)
        });
        let private = around.and_then(|around| self.classes.private_of(around, name));
        match private {
            Some(method) if is_exact => Ok(Callee::ForClass(method, class.name).into()),
            Some(method) => Ok(Callee::ForAnyClass(method).into()),
            None if is_exact => self.classes.of_class(class, name, OBJECT_FALLBACK),
            None => self.classes.any_of(class, name, OBJECT_FALLBACK),
        }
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

fn of_both(left: Callees, right: Callees) -> Callees {
    let functions = |callees: &Callees| -> Vec<_> {
        let functions = callees.functions.iter();
        functions.map(Callee::function).collect()
    };
    let of_right = functions(&right);
    let callees = left.functions.iter();
    let common: Vec<_> = callees
        .filter(|callee| of_right.contains(&callee.function()))
        .cloned()
        .collect();
    if common.is_empty() {
        left.join(right)
    } else {
        Callees::functions(common)
    }
}
