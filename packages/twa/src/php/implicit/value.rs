use super::magic::{Magic, WALK, only_promises};
use crate::php::body::Body;
use crate::php::callees::{Callee, Callees, Member};
use crate::php::reason::{ANY_OBJECT, NO_CLASS, NO_PARENT};
use crate::php::types::atoms;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::Expression;
use mago_word::ascii_lowercase_word;

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn kinds(&self, expression: &Expression<'arena>) -> Vec<&'c TAtomic> {
        self.kind(expression).map(atoms).unwrap_or_default()
    }

    pub(super) fn walk_items(&mut self, value: &'arena Expression<'arena>) {
        for magic in WALK {
            self.call_magic(value, magic);
        }
    }

    pub(super) fn call_magic(&mut self, value: &'arena Expression<'arena>, magic: Magic) {
        self.call_magic_of(value, &self.kinds(value), magic);
    }

    pub(super) fn call_magic_of(
        &mut self,
        value: &'arena Expression<'arena>,
        kinds: &[&'c TAtomic],
        magic: Magic,
    ) {
        let targets = kinds.iter().map(|atomic| self.magic_of(atomic, magic));
        let target = targets.fold(Callees::default(), Callees::join);
        if target.is_empty() {
            return;
        }
        let owner = self.object_of_caller(value, kinds);
        let owner = owner.filter(|_| self.class().is_some_and(|class| self.has(class, magic)));
        let member = Member::Method(ascii_lowercase_word(magic.name.as_bytes()));
        let target = self.of_caller(owner, member, target);
        self.record_magic(value.span(), kinds, magic.name, target);
    }

    pub(super) fn record_magic(
        &mut self,
        at: Span,
        kinds: &[&TAtomic],
        method: &str,
        target: Callees,
    ) {
        let name = |body: &Self| {
            let owner = body.names_of_classes(kinds);
            let owner = owner.unwrap_or_else(|| "object".to_string());
            format!("{owner}::{method}")
        };
        self.record(at, name, target, vec![]);
    }

    fn magic_of(&self, atomic: &TAtomic, magic: Magic) -> Callees {
        let name = match atomic {
            TAtomic::Object(object) => object.get_name(),
            TAtomic::Reference(_) => return magic.of_unknown(NO_CLASS),
            _ => return Callees::nothing(),
        };
        let Some(name) = name else {
            return magic.of_unknown(ANY_OBJECT);
        };
        match self.classes.find(name.as_bytes()) {
            _ if only_promises(name.as_bytes()) => Callees::nothing(),
            Some(class) if self.has(class, magic) => {
                let method = ascii_lowercase_word(magic.name.as_bytes());
                self.method_of_known(class, method, self.classes.is_exact(class))
                    .unwrap_or_else(Callees::unknown)
            }
            Some(class) if self.classes.lacks_a_parent(class) => magic.of_unknown(NO_PARENT),
            Some(class) => self.magic_of_descendants(class, magic),
            None => magic.of_unknown(NO_CLASS),
        }
    }

    fn magic_of_descendants(&self, class: &'c ClassLikeMetadata, magic: Magic) -> Callees {
        let name = ascii_lowercase_word(magic.name.as_bytes());
        let method = |class: &'c ClassLikeMetadata| {
            let method = self.classes.method(class, name);
            method.filter(|_| self.has(class, magic))
        };
        let classes = self.classes.creatable(class);
        let methods = self.classes.each_seen(classes, method).into_iter();
        let methods = methods.map(|method| Callee::ForAnyClass(method).into());
        methods.fold(Callees::nothing(), Callees::join)
    }

    fn has(&self, class: &ClassLikeMetadata, magic: Magic) -> bool {
        let codebase = self.classes.codebase;
        let implements = magic.interface.is_none_or(|interface| {
            codebase.is_instance_of(class.name.as_bytes(), interface.as_bytes())
        });
        let name = ascii_lowercase_word(magic.name.as_bytes());
        implements && self.classes.declared(class, name).is_some()
    }
}
