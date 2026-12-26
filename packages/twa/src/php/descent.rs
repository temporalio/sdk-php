use super::callees::{Callee, Callees};
use super::classes::{Answer, Classes};
use super::reason::NO_IMPLEMENTATION;
use crate::graph::FunctionId;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_word::{Word, word};

impl<'c> Classes<'c> {
    pub fn is_exact(&self, class: &ClassLikeMetadata) -> bool {
        let has_descendant = || self.descendants(class).any(|class| self.sees(class));
        can_be_created(class) && (class.flags.is_final() || !has_descendant())
    }

    pub fn exact_class_around(&self, function: FunctionId) -> Option<&'c ClassLikeMetadata> {
        let (owner, _) = self.functions.name_of(self.functions.outermost(function))?;
        let is_exact = |class: &&ClassLikeMetadata| {
            let classes = self.seen_from(class.span.file_id);
            classes.is_exact(class)
        };
        self.find(owner.as_bytes()).filter(is_exact)
    }

    pub fn any_of(&self, class: &'c ClassLikeMetadata, name: Word, fallback: &str) -> Answer {
        if self.is_exact(class) {
            return self.of_class(class, name, fallback);
        }
        if let Some(method) = self.method(class, name)
            && self.is_final(class, name)
        {
            return Ok(Callee::ForAnyClass(method).into());
        }
        let has_fallback = class.kind.is_trait() || self.declared(class, word(fallback)).is_some();
        let seen_from = |class: &ClassLikeMetadata| {
            self.method(class, name).or_else(|| {
                self.fallback(class, name, fallback)
                    .filter(|_| has_fallback)
            })
        };
        let mut methods = self.each_seen(self.creatable(class), seen_from);
        if methods.is_empty() {
            methods.extend(seen_from(class));
        }
        if methods.is_empty() {
            return self.absent(class, name);
        }
        let callees = methods.into_iter().map(Callee::ForAnyClass).collect();
        Ok(Callees::default().join(Callees::functions(callees)))
    }

    pub fn any_constructor(&self, class: &'c ClassLikeMetadata) -> Callees {
        if self.is_exact(class) {
            return self.constructor(class);
        }
        let constructors = self.each_seen(self.creatable(class), |class| {
            Some(self.constructor_as(class, Callee::ForAnyClass))
        });
        constructors
            .into_iter()
            .reduce(Callees::join)
            .unwrap_or(Callees::unknown(NO_IMPLEMENTATION))
    }

    pub fn each_seen<T>(
        &self,
        classes: impl Iterator<Item = &'c ClassLikeMetadata> + Clone,
        find: impl Fn(&'c ClassLikeMetadata) -> Option<T>,
    ) -> Vec<T> {
        let seen = classes.clone().filter(|class| self.sees(class));
        let found: Vec<_> = seen.filter_map(&find).collect();
        if found.is_empty() {
            classes.filter_map(find).collect()
        } else {
            found
        }
    }

    fn sees(&self, class: &ClassLikeMetadata) -> bool {
        self.is_development || !self.development.has(class.span.file_id)
    }

    pub(super) fn creatable(
        &self,
        class: &'c ClassLikeMetadata,
    ) -> impl Iterator<Item = &'c ClassLikeMetadata> + Clone + use<'c> {
        std::iter::once(class)
            .filter(|class| can_be_created(class))
            .chain(self.descendants(class))
    }

    fn descendants(
        &self,
        class: &ClassLikeMetadata,
    ) -> impl Iterator<Item = &'c ClassLikeMetadata> + Clone + use<'c> {
        let codebase = self.codebase;
        let names = codebase
            .all_class_like_descendants
            .get(&class.name)
            .into_iter()
            .flatten();
        names
            .filter_map(|name| codebase.class_likes.get(name))
            .map(Box::as_ref)
            .filter(|class| can_be_created(class))
    }
}

pub fn can_be_created(class: &ClassLikeMetadata) -> bool {
    class.kind.is_enum() || (class.kind.is_class() && !class.flags.is_abstract())
}
