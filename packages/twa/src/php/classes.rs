use super::borders::Borders;
use super::callees::{Callee, Callees};
use super::development::Development;
use super::functions::{Functions, Name};
use super::reason::{NO_CLASS, NO_FUNCTION, NO_IMPLEMENTATION, NO_METHOD, NO_PARENT};
use crate::graph::{FunctionId, Reason};
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::MethodMetadata;
use mago_database::file::FileId;
use mago_word::{Word, ascii_lowercase_word, empty_word, word};

pub type Answer = Result<Callees, Reason>;

pub const OBJECT_FALLBACK: &str = "__call";
pub const CLASS_FALLBACK: &str = "__callstatic";

#[derive(Clone, Copy)]
pub struct Classes<'c> {
    pub codebase: &'c CodebaseMetadata,
    pub functions: &'c Functions,
    pub development: &'c Development,
    pub is_development: bool,
    pub borders: Borders,
}

pub fn any_answer(answers: impl IntoIterator<Item = Answer>) -> Answer {
    let mut found: Option<Callees> = None;
    let mut miss = NO_METHOD;
    for answer in answers {
        match answer {
            Ok(callees) => found = Some(found.unwrap_or_default().join(callees)),
            Err(reason) => miss = reason,
        }
    }
    found.ok_or(miss)
}

impl<'c> Classes<'c> {
    pub fn new(
        codebase: &'c CodebaseMetadata,
        functions: &'c Functions,
        development: &'c Development,
        borders: Borders,
    ) -> Self {
        Self {
            codebase,
            functions,
            development,
            is_development: false,
            borders,
        }
    }

    pub fn seen_from(self, file: FileId) -> Self {
        Self {
            is_development: self.development.has(file),
            ..self
        }
    }

    pub fn find(&self, name: &[u8]) -> Option<&'c ClassLikeMetadata> {
        self.codebase
            .get_class_like(name.strip_prefix(b"\\").unwrap_or(name))
    }

    pub fn function(&self, name: &[u8]) -> Option<FunctionId> {
        let name = name.strip_prefix(b"\\").unwrap_or(name);
        self.functions
            .by_name(&(empty_word(), ascii_lowercase_word(name)))
    }

    pub fn of_class(&self, class: &ClassLikeMetadata, name: Word, fallback: &str) -> Answer {
        let method = self.method_or_fallback(class, name, fallback);
        let callee = method.map(|method| Callee::ForClass(method, class.name).into());
        callee.map_or_else(|| self.absent(class, name), Ok)
    }

    pub fn exactly(&self, class: &ClassLikeMetadata, name: Word, fallback: &str) -> Answer {
        match self.method_or_fallback(class, name, fallback) {
            Some(method) if !self.is_static(method) => Ok(Callee::ForAnyClass(method).into()),
            _ => self.of_class(class, name, fallback),
        }
    }

    pub fn named(&self, class: &'c ClassLikeMetadata, name: Word) -> Answer {
        match self.declared(class, name) {
            Some((_, method)) if method.is_static => self.exactly(class, name, CLASS_FALLBACK),
            _ => self.any_of(class, name, OBJECT_FALLBACK),
        }
    }

    pub fn private_of(&self, class: &ClassLikeMetadata, name: Word) -> Option<FunctionId> {
        let is_private = self.declared(class, name)?.1.visibility.is_private();
        self.method(class, name).filter(|_| is_private)
    }

    pub fn constructor(&self, class: &ClassLikeMetadata) -> Callees {
        self.constructor_as(class, |method| Callee::ForClass(method, class.name))
    }

    pub fn text(&self, name: &[u8]) -> Answer {
        if let Some(at) = name.windows(2).position(|pair| pair == b"::") {
            let method = ascii_lowercase_word(&name[at + 2..]);
            return self
                .find(&name[..at])
                .ok_or(NO_CLASS)
                .and_then(|class| self.exactly(class, method, CLASS_FALLBACK));
        }
        let function = self.function(name).ok_or(NO_FUNCTION)?;
        Ok(Callee::ForAnyClass(function).into())
    }

    pub fn method_or_fallback(
        &self,
        class: &ClassLikeMetadata,
        name: Word,
        fallback: &str,
    ) -> Option<FunctionId> {
        self.method(class, name)
            .or_else(|| self.fallback(class, name, fallback))
    }

    pub fn static_fallback(&self, class: &ClassLikeMetadata) -> &'static str {
        if self.declared(class, word(CLASS_FALLBACK)).is_some() {
            CLASS_FALLBACK
        } else {
            OBJECT_FALLBACK
        }
    }

    pub fn is_closed(&self, function: FunctionId) -> bool {
        let place = self.functions.row(function).place.as_ref();
        place.is_some_and(|place| (self.borders.is_closed)(&place.file))
    }

    pub fn is_static(&self, method: FunctionId) -> bool {
        let name = self.functions.name_of(method);
        let metadata = name.and_then(|name| self.codebase.function_likes.get(name));
        let method = metadata.and_then(|metadata| metadata.method_metadata.as_ref());
        method.is_some_and(|method| method.is_static)
    }

    pub(super) fn constructor_as(
        &self,
        class: &ClassLikeMetadata,
        callee: impl Fn(FunctionId) -> Callee,
    ) -> Callees {
        match self.method(class, word("__construct")) {
            Some(method) => callee(method).into(),
            None if self.lacks_a_parent(class) => Callees::unknown(NO_PARENT),
            None => Callees::nothing(),
        }
    }

    pub(super) fn fallback(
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

    pub(super) fn method(&self, class: &ClassLikeMetadata, name: Word) -> Option<FunctionId> {
        self.functions.by_name(&self.declared(class, name)?.0)
    }

    pub(super) fn is_final(&self, class: &ClassLikeMetadata, name: Word) -> bool {
        self.declared(class, name)
            .is_some_and(|(_, method)| method.is_final)
    }

    pub(super) fn declared(
        &self,
        class: &ClassLikeMetadata,
        name: Word,
    ) -> Option<(Name, &'c MethodMetadata)> {
        let id = self
            .codebase
            .get_declaring_method_identifier(&MethodIdentifier::new(class.name, name));
        let metadata = self.codebase.get_method_by_id(&id)?;
        let class = ascii_lowercase_word(id.get_class_name().as_bytes());
        let name = (class, ascii_lowercase_word(id.get_method_name().as_bytes()));
        let is_a_function =
            !metadata.flags.is_magic_method() || self.functions.by_name(&name).is_some();
        let method = metadata.method_metadata.as_ref();
        method
            .filter(|_| is_a_function)
            .map(|method| (name, method))
    }

    pub fn absent(&self, class: &ClassLikeMetadata, name: Word) -> Answer {
        if self.lacks_a_parent(class) {
            return Ok(Callees::unknown(NO_PARENT));
        }
        if self.declared(class, name).is_some() {
            return Ok(Callees::unknown(NO_IMPLEMENTATION));
        }
        Err(NO_METHOD)
    }

    pub(super) fn lacks_a_parent(&self, class: &ClassLikeMetadata) -> bool {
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
