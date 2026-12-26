use foldhash::HashMap;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::attribute::AttributeMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::TType;
use mago_word::{Word, ascii_lowercase_word};

#[derive(Default)]
pub struct Families(HashMap<Word, Family>);

struct Family {
    relatives: Vec<Word>,
    attributes: Vec<Word>,
    methods: Vec<Method>,
}

struct Method {
    name: Word,
    attributes: Vec<Attribute>,
}

pub struct Attribute {
    name: Word,
    pub values: Vec<Word>,
}

impl Families {
    pub fn of(codebase: &CodebaseMetadata) -> Self {
        let classes = codebase.class_likes.iter();
        let families = classes.map(|(name, class)| (*name, Family::of(codebase, class)));
        Self(families.collect())
    }

    pub fn knows(&self, class: &str) -> bool {
        self.0.contains_key(&word_of(class))
    }

    pub fn is_a(&self, class: &str, parent: &str) -> Option<bool> {
        let (class, parent) = (word_of(class), word_of(parent));
        if class == parent {
            return Some(true);
        }
        let family = self.0.get(&class)?;
        Some(family.relatives.contains(&parent))
    }

    pub fn has(&self, class: &str, attributes: &[&str]) -> bool {
        let family = self.0.get(&word_of(class));
        family.is_some_and(|family| {
            let mut own = family.attributes.iter();
            own.any(|own| attributes.iter().any(|name| word_of(name) == *own))
        })
    }

    pub fn attribute_of(&self, class: &str, method: &str, attribute: &str) -> Option<&Attribute> {
        let (method, attribute) = (word_of(method), word_of(attribute));
        let family = self.0.get(&word_of(class))?;
        let relatives = family.relatives.iter();
        let relatives = relatives.filter_map(|name| self.0.get(name));
        let methods = [family].into_iter().chain(relatives);
        let methods = methods.flat_map(|family| &family.methods);
        let mut attributes = methods
            .filter(|found| found.name == method)
            .flat_map(|found| &found.attributes);
        attributes.find(|found| found.name == attribute)
    }

    pub fn is_ever(&self, method: &str, attribute: &str) -> bool {
        let (method, attribute) = (word_of(method), word_of(attribute));
        let methods = self.0.values().flat_map(|family| &family.methods);
        let mut attributes = methods
            .filter(|found| found.name == method)
            .flat_map(|found| &found.attributes);
        attributes.any(|found| found.name == attribute)
    }

    pub fn methods_with(&self, attributes: &[&str]) -> impl Iterator<Item = Word> + '_ {
        let names: Vec<_> = attributes.iter().map(|name| word_of(name)).collect();
        let families = self.0.values();
        let families =
            families.filter(move |family| family.attributes.iter().any(|own| names.contains(own)));
        let methods = families.flat_map(|family| &family.methods);
        methods.map(|method| method.name)
    }
}

impl Family {
    fn of(codebase: &CodebaseMetadata, class: &ClassLikeMetadata) -> Self {
        let relatives = class.all_parent_classes.iter();
        let relatives = relatives
            .chain(&class.all_parent_interfaces)
            .chain(&class.used_traits);
        let methods = class.methods.iter().map(|name| {
            let method = codebase.function_likes.get(&(class.name, *name));
            let attributes = method.map_or(&[][..], |method| &method.attributes);
            Method {
                name: *name,
                attributes: attributes.iter().map(Attribute::of).collect(),
            }
        });
        Self {
            relatives: relatives.copied().collect(),
            attributes: names(&class.attributes),
            methods: methods
                .filter(|method| !class.attributes.is_empty() || !method.attributes.is_empty())
                .collect(),
        }
    }
}

impl Attribute {
    fn of(attribute: &AttributeMetadata) -> Self {
        let values = attribute.arguments.iter();
        let values = values.filter_map(|argument| argument.value_type.as_ref());
        Self {
            name: ascii_lowercase_word(attribute.name.as_bytes()),
            values: values.map(|value| value.get_id()).collect(),
        }
    }
}

fn names(attributes: &[AttributeMetadata]) -> Vec<Word> {
    let attributes = attributes.iter();
    attributes
        .map(|attribute| ascii_lowercase_word(attribute.name.as_bytes()))
        .collect()
}

fn word_of(name: &str) -> Word {
    ascii_lowercase_word(name.as_bytes())
}
