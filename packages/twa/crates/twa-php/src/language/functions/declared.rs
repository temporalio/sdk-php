use super::super::classes;
use super::super::types::Types;
use crate::versions::Versions;
use twa_ir::graph::Name;
use twa_ir::value::{Atom, Content, Kinds};

#[derive(Clone, Debug)]
pub struct Declared {
    pub types: Types,
    pub classes: Vec<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: &'static str,
    pub declared: Declared,
    pub is_written: bool,
    pub is_variadic: bool,
    pub is_optional: bool,
    pub is_callback: bool,
}

#[derive(Clone, Debug)]
pub struct Signature {
    pub name: &'static str,
    pub is_static: bool,
    pub versions: Versions,
    pub result: Declared,
    pub parameters: Vec<Parameter>,
}

impl Declared {
    pub fn parse(text: &'static str, owner: &'static str) -> Self {
        let mut declared = Self { types: Types::NONE, classes: vec![] };
        for name in text.split(',') {
            let name = name.split('&').next().unwrap_or(name);
            match simple(name) {
                Some(types) => declared.types |= types,
                None => declared.classes.push(classes::original(if matches!(name, "static" | "self") { owner } else { name })),
            }
        }

        declared
    }

    pub fn content(&self) -> Content {
        let mut content = self.types.content();
        for class in &self.classes {
            content.join(&Content::instance((*class).into()), &mut vec![]);
        }

        content
    }

    pub fn is_number(&self) -> bool {
        self.classes.is_empty() && self.types.is_only(Types::NUMBER | Types::BOOL | Types::NOTHING)
    }

    pub fn can_return(&self) -> bool {
        !self.types.is_empty() || !self.classes.is_empty()
    }

    pub fn accepts(&self, part: &Content) -> bool {
        let types = Types::of(part);
        let is_known_class = |class: &Name| self.classes.iter().any(|own| classes::is_a(class, own));
        let has_known_classes = !part.kinds().has(Kinds::OBJECT)
            && part.classes().iter().all(is_known_class)
            && part.atoms().iter().all(|atom| !matches!(atom, Atom::Object(_, class) if !is_known_class(class)));

        types.is_only(self.accepted()) || types == Types::OBJECT && has_known_classes
    }

    fn accepted(&self) -> Types {
        if self.types.has(Types::FLOAT) { self.types | Types::INT } else { self.types }
    }
}

fn simple(name: &str) -> Option<Types> {
    Some(match name {
        "" => Types::TEXT | Types::ARRAY | Types::ANY_OBJECT,
        "mixed" | "resource" | "open-resource" | "closed-resource" => Types::MIXED,
        "null" | "void" => Types::NULL,
        "never" => Types::NONE,
        "bool" => Types::BOOL,
        "true" => Types::TRUE,
        "false" => Types::FALSE,
        "int" => Types::INT,
        "float" => Types::FLOAT,
        "string" => Types::TEXT,
        "array" | "list" => Types::ARRAY,
        "iterable" => Types::ARRAY | Types::OBJECT,
        "object" => Types::ANY_OBJECT,
        "closure" => Types::CLOSURE,
        _ => return None,
    })
}

impl Signature {
    pub fn parse(line: &'static str) -> Option<Self> {
        let mut columns = line.split('\t');
        let (name, marks, result) = (columns.next()?, columns.next()?, columns.next()?);
        let (owner, method) = name.split_once("::").unwrap_or(("", name));
        let result = if method == "__construct" { "null" } else { result };
        let parameters = columns.filter_map(|column| parameter(column, owner)).collect();

        Some(Self { name, is_static: marks.contains('s'), versions: versions(marks), result: Declared::parse(result, owner), parameters })
    }

    pub fn has_receiver(&self) -> bool {
        self.name.contains("::") && !self.is_static
    }

    pub fn written(&self) -> impl Iterator<Item = usize> {
        self.parameters.iter().enumerate().filter(|(_, parameter)| parameter.is_written).map(|(position, _)| position)
    }
}

fn versions(marks: &str) -> Versions {
    marks.split_once('v').map_or(Versions::ALL, |(_, minors)| Versions::of(minors.chars().filter_map(|minor| minor.to_digit(10))))
}

fn parameter(column: &'static str, owner: &'static str) -> Option<Parameter> {
    let mut parts = column.split(':');
    let (name, types, marks) = (parts.next()?, parts.next()?, parts.next()?);
    let is_variadic = marks.contains('+');

    Some(Parameter {
        name,
        declared: Declared::parse(types, owner),
        is_written: marks.contains('&'),
        is_variadic,
        is_optional: is_variadic || marks.contains('?'),
        is_callback: marks.contains('@'),
    })
}
