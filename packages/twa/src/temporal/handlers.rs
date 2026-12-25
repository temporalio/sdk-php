use super::attributes::{HANDLERS, WORKFLOW, WORKFLOW_METHOD, has};
use crate::php::{Name, can_be_created};
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_word::{Word, word};

const CONSTRUCTOR: &str = "__construct";

pub fn handlers(codebase: &CodebaseMetadata) -> Vec<Name> {
    let classes = codebase.class_likes.values();
    let own = classes.filter(|class| class.flags.is_user_defined() && can_be_created(class));
    let families = own.map(|class| Family::of(codebase, class));
    let workflows = families.filter(Family::is_a_workflow);
    workflows.flat_map(|workflow| workflow.names()).collect()
}

struct Family<'c> {
    codebase: &'c CodebaseMetadata,
    class: &'c ClassLikeMetadata,
    members: Vec<&'c ClassLikeMetadata>,
}

impl<'c> Family<'c> {
    fn of(codebase: &'c CodebaseMetadata, class: &'c ClassLikeMetadata) -> Self {
        let parents = class.all_parent_classes.iter();
        let names = parents
            .chain(&class.all_parent_interfaces)
            .chain(&class.used_traits);
        let members = names.filter_map(|name| codebase.class_likes.get(name));
        Self {
            codebase,
            class,
            members: members.map(Box::as_ref).chain([class]).collect(),
        }
    }

    fn is_a_workflow(&self) -> bool {
        let mut members = self.members.iter();
        members.any(|member| has(&member.attributes, WORKFLOW))
            && self.handlers(WORKFLOW_METHOD).next().is_some()
    }

    fn names(&self) -> Vec<Name> {
        let names = self.handlers(HANDLERS).chain([word(CONSTRUCTOR)]);
        names.map(|name| (self.class.name, name)).collect()
    }

    fn handlers(&self, attributes: &'static [&str]) -> impl Iterator<Item = Word> + '_ {
        let names = self.class.declaring_method_ids.keys().copied();
        names.filter(move |name| {
            self.is_callable(*name)
                && self
                    .declarations(*name)
                    .any(|method| has(&method.attributes, attributes))
        })
    }

    fn is_callable(&self, name: Word) -> bool {
        let method = self
            .codebase
            .get_declaring_method(self.class.name.as_bytes(), name.as_bytes());
        method
            .and_then(|method| method.method_metadata.as_ref())
            .is_some_and(|method| method.visibility.is_public() && !method.is_static)
    }

    fn declarations(&self, name: Word) -> impl Iterator<Item = &'c FunctionLikeMetadata> + '_ {
        let members = self.members.iter();
        members
            .filter_map(move |member| self.codebase.function_likes.get(&(member.name, name)))
            .map(Box::as_ref)
    }
}
