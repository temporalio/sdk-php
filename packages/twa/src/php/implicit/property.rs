use super::magic::only_promises;
use super::steps::Step;
use crate::graph::FunctionId;
use crate::php::body::Body;
use crate::php::callees::{Callee, Callees};
use crate::php::types::literal_text;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::property::PropertyMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_span::HasSpan;
use mago_syntax::cst::{ClassLikeMemberSelector, Expression};
use mago_word::{Word, ascii_lowercase_word, word};

impl Step {
    fn method(self) -> &'static str {
        match self {
            Self::Exists => "__isset",
            Self::Read => "__get",
            Self::Write => "__set",
            Self::Remove => "__unset",
        }
    }

    fn hook(self) -> Option<&'static str> {
        match self {
            Self::Exists | Self::Read => Some("get"),
            Self::Write => Some("set"),
            Self::Remove => None,
        }
    }
}

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn property(
        &mut self,
        node: &impl HasSpan,
        object: &'arena Expression<'arena>,
        selector: &'arena ClassLikeMemberSelector<'arena>,
    ) {
        let kinds = self.kinds(object);
        let names = self.names_of_properties(selector);
        for step in self.uses.take(node, object) {
            let objects = kinds.iter().filter(|atomic| !atomic.is_null());
            let members = objects.flat_map(|atomic| {
                let members = names.iter();
                members.map(|name| self.member_of(atomic, *name, *step))
            });
            let target = members.fold(Callees::default(), Callees::join);
            if !target.is_empty() {
                self.record_magic(selector.span(), &kinds, step.method(), target);
            }
        }
    }

    fn names_of_properties(
        &self,
        selector: &'arena ClassLikeMemberSelector<'arena>,
    ) -> Vec<Option<Word>> {
        let kind = match selector {
            ClassLikeMemberSelector::Identifier(name) => return vec![Some(property(name.value))],
            ClassLikeMemberSelector::Variable(variable) => self.kind_of(variable),
            ClassLikeMemberSelector::Expression(selector) => self.kind(selector.expression),
            ClassLikeMemberSelector::Missing(_) => None,
        };
        kind.map_or(vec![None], |kind| {
            let names = kind.types.iter();
            let names = names.map(|atomic| literal_text(atomic).map(property));
            names.collect()
        })
    }

    fn member_of(&self, atomic: &TAtomic, name: Option<Word>, step: Step) -> Callees {
        let class = match atomic {
            TAtomic::Object(object) => object.get_name(),
            _ => None,
        };
        let class = class.filter(|name| !only_promises(name.as_bytes()));
        let Some(class) = class.and_then(|name| self.classes.find(name.as_bytes())) else {
            return Callees::nothing();
        };
        let member = |class| Some(self.member_of_class(class, name, step));
        let creatable = self.classes.creatable(class);
        let mut members = self.classes.each_seen(creatable, member);
        if members.is_empty() {
            members.extend(member(class));
        }
        members.into_iter().fold(Callees::default(), Callees::join)
    }

    fn member_of_class(
        &self,
        class: &'c ClassLikeMetadata,
        name: Option<Word>,
        step: Step,
    ) -> Callees {
        let function = match name.and_then(|name| self.property_of(class, name)) {
            Some(property) => self.hook_of(property, step),
            None => {
                let method = ascii_lowercase_word(step.method().as_bytes());
                self.classes.method(class, method)
            }
        };
        let function = function.filter(|function| *function != self.scope().function);
        let callee = |function| {
            if self.classes.is_exact(class) {
                Callee::ForClass(function, class.name)
            } else {
                Callee::ForAnyClass(function)
            }
        };
        let target = function.map_or_else(Callees::nothing, |function| callee(function).into());
        Callees {
            nothing: target.nothing || name.is_none() || self.classes.lacks_a_parent(class),
            ..target
        }
    }

    fn property_of(
        &self,
        class: &'c ClassLikeMetadata,
        name: Word,
    ) -> Option<&'c PropertyMetadata> {
        let around = self.class();
        let is_user = |around: &ClassLikeMetadata| class.used_traits.contains(&around.name);
        let around = if around.is_some_and(is_user) {
            Some(class)
        } else {
            around
        };
        self.classes.visible_property(class, name, around)
    }

    fn hook_of(&self, property: &PropertyMetadata, step: Step) -> Option<FunctionId> {
        let functions = self.classes.functions;
        let innermost = Some(self.scope().function);
        let mut hooks = property.hooks.values();
        if hooks.any(|hook| functions.at(hook.span) == innermost) {
            return None;
        }
        let hook = property.hooks.get(&word(step.hook()?))?;
        functions.at(hook.span)
    }
}

fn property(name: &[u8]) -> Word {
    word([b"$", name].concat())
}
