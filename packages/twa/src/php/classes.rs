use super::functions::{Functions, Name};
use super::reason::{NO_CLASS, NO_FUNCTION, NO_IMPLEMENTATION, NO_METHOD, NO_PARENT};
use crate::graph::{FunctionId, Reason, Target};
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::MethodMetadata;
use mago_word::{Word, ascii_lowercase_word, empty_word, word};

pub type Answer = Result<Target, Reason>;

pub const OBJECT_FALLBACK: &str = "__call";
pub const CLASS_FALLBACK: &str = "__callstatic";

#[derive(Clone, Copy)]
pub struct Classes<'c> {
    pub codebase: &'c CodebaseMetadata,
    pub functions: &'c Functions,
}

pub fn any_answer(answers: impl IntoIterator<Item = Answer>) -> Answer {
    let mut found: Option<Target> = None;
    let mut miss = NO_METHOD;
    for answer in answers {
        match answer {
            Ok(target) => found = Some(found.unwrap_or_default().join(target)),
            Err(reason) => miss = reason,
        }
    }
    found.ok_or(miss)
}

impl<'c> Classes<'c> {
    pub fn find(&self, name: &[u8]) -> Option<&'c ClassLikeMetadata> {
        self.codebase
            .get_class_like(name.strip_prefix(b"\\").unwrap_or(name))
    }

    pub fn function(&self, name: &[u8]) -> Option<FunctionId> {
        let name = name.strip_prefix(b"\\").unwrap_or(name);
        self.functions
            .by_name(&(empty_word(), ascii_lowercase_word(name)))
    }

    pub fn exactly(&self, class: &ClassLikeMetadata, name: Word, fallback: &str) -> Answer {
        let method = self
            .method(class, name)
            .or_else(|| self.fallback(class, name, fallback));
        method
            .map(Target::function)
            .map_or_else(|| self.absent(class, name), Ok)
    }

    pub fn any_of(&self, class: &ClassLikeMetadata, name: Word, fallback: &str) -> Answer {
        if let Some(method) = self.method(class, name)
            && self.is_final(class, name)
        {
            return Ok(Target::function(method));
        }
        let has_fallback = class.kind.is_trait() || self.declared(class, word(fallback)).is_some();
        let seen_from = |class: &ClassLikeMetadata| {
            self.method(class, name).or_else(|| {
                self.fallback(class, name, fallback)
                    .filter(|_| has_fallback)
            })
        };
        let mut functions: Vec<_> = self.descendants(class).filter_map(seen_from).collect();
        if functions.is_empty() || can_be_created(class) {
            functions.extend(seen_from(class));
        }
        if functions.is_empty() {
            return self.absent(class, name);
        }
        Ok(Target::default().join(Target::functions(functions)))
    }

    pub fn named(&self, class: &ClassLikeMetadata, name: Word) -> Answer {
        match self.declared(class, name) {
            Some((_, method)) if method.is_static => self.exactly(class, name, CLASS_FALLBACK),
            _ => self.any_of(class, name, OBJECT_FALLBACK),
        }
    }

    pub fn private_of(&self, class: &ClassLikeMetadata, name: Word) -> Option<FunctionId> {
        let is_private = self.declared(class, name)?.1.visibility.is_private();
        self.method(class, name).filter(|_| is_private)
    }

    pub fn constructor(&self, class: &ClassLikeMetadata) -> Target {
        match self.method(class, word("__construct")) {
            Some(method) => Target::function(method),
            None if self.lacks_a_parent(class) => Target::unknown(NO_PARENT),
            None => Target::nothing(),
        }
    }

    pub fn any_constructor(&self, class: &ClassLikeMetadata) -> Target {
        let classes = std::iter::once(class)
            .filter(|class| can_be_created(class))
            .chain(self.descendants(class));
        classes
            .map(|class| self.constructor(class))
            .reduce(Target::join)
            .unwrap_or(Target::unknown(NO_IMPLEMENTATION))
    }

    pub fn text(&self, name: &[u8]) -> Answer {
        if let Some(at) = name.windows(2).position(|pair| pair == b"::") {
            let method = ascii_lowercase_word(&name[at + 2..]);
            return self
                .find(&name[..at])
                .ok_or(NO_CLASS)
                .and_then(|class| self.exactly(class, method, CLASS_FALLBACK));
        }
        self.function(name).map(Target::function).ok_or(NO_FUNCTION)
    }

    fn fallback(
        &self,
        class: &ClassLikeMetadata,
        name: Word,
        fallback: &str,
    ) -> Option<FunctionId> {
        if self.declared(class, name).is_some() {
            None
        } else {
            self.method(class, word(fallback))
        }
    }

    fn method(&self, class: &ClassLikeMetadata, name: Word) -> Option<FunctionId> {
        self.functions.by_name(&self.declared(class, name)?.0)
    }

    fn is_final(&self, class: &ClassLikeMetadata, name: Word) -> bool {
        self.declared(class, name)
            .is_some_and(|(_, method)| method.is_final)
    }

    fn declared(
        &self,
        class: &ClassLikeMetadata,
        name: Word,
    ) -> Option<(Name, &'c MethodMetadata)> {
        let id = self
            .codebase
            .get_declaring_method_identifier(&MethodIdentifier::new(class.name, name));
        let metadata = self.codebase.get_method_by_id(&id)?;
        let is_only_documented = metadata.flags.is_magic_method();
        let class = ascii_lowercase_word(id.get_class_name().as_bytes());
        let name = ascii_lowercase_word(id.get_method_name().as_bytes());
        metadata
            .method_metadata
            .as_ref()
            .filter(|_| !is_only_documented)
            .map(|method| ((class, name), method))
    }

    fn descendants(
        &self,
        class: &ClassLikeMetadata,
    ) -> impl Iterator<Item = &'c ClassLikeMetadata> + use<'c> {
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

    fn absent(&self, class: &ClassLikeMetadata, name: Word) -> Answer {
        if self.lacks_a_parent(class) {
            return Ok(Target::unknown(NO_PARENT));
        }
        if self.declared(class, name).is_some() {
            return Ok(Target::unknown(NO_IMPLEMENTATION));
        }
        Err(NO_METHOD)
    }

    fn lacks_a_parent(&self, class: &ClassLikeMetadata) -> bool {
        let parents = class
            .all_parent_classes
            .iter()
            .chain(&class.all_parent_interfaces)
            .chain(&class.used_traits);
        class.incomplete_hierarchy_dependencies().next().is_some()
            || parents
                .map(|parent| self.codebase.class_likes.get(parent))
                .any(|parent| {
                    parent.is_none_or(|parent| {
                        parent.incomplete_hierarchy_dependencies().next().is_some()
                    })
                })
    }
}

fn can_be_created(class: &ClassLikeMetadata) -> bool {
    class.kind.is_enum() || (class.kind.is_class() && !class.flags.is_abstract())
}
