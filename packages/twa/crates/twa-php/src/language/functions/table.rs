use super::super::effects::{Class, function_class};
use super::super::{classes, libraries};
use super::declared::{Parameter, Signature};
use super::effect::{effect, written};
use super::fact::Fact;
use super::versioned::{absent, joined};
use super::{arrays, callbacks, data, dates, defaults, files, generators, kinds, markup, multibyte, numbers, patterns, surroundings, texts, throwable, time};
use crate::versions::Versions;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use twa_ir::effect::Effect;
use twa_ir::graph::{Meaning, Row};
use twa_ir::value::Content;

const ELEMENT_OF: &str = "in_array";
const FIRST: usize = 1000;
const FIRST_WRITTEN: usize = 1_000_000;
const MOST_WRITTEN: usize = 16;
const FUNCTIONS: &str = include_str!(concat!(env!("OUT_DIR"), "/functions.txt"));
const METHODS: &str = include_str!(concat!(env!("OUT_DIR"), "/methods.txt"));
const FACTS: [&[Fact]; 16] = [
    arrays::ROWS,
    callbacks::ROWS,
    data::ROWS,
    dates::ROWS,
    defaults::ROWS,
    files::ROWS,
    generators::ROWS,
    kinds::ROWS,
    markup::ROWS,
    multibyte::ROWS,
    numbers::ROWS,
    patterns::ROWS,
    surroundings::ROWS,
    texts::ROWS,
    throwable::ROWS,
    time::ROWS,
];

struct Entry {
    signature: Signature,
    fact: Option<&'static Fact>,
    class: Option<Class>,
    older: Vec<Older>,
}

struct Older {
    signature: Signature,
    fact: &'static Fact,
}

struct Table {
    entries: Vec<Entry>,
    positions: HashMap<&'static str, usize>,
}

#[derive(Clone, Copy)]
pub struct Function {
    position: usize,
    entry: &'static Entry,
}

impl Entry {
    fn of(signature: Signature, facts: &[&'static Fact]) -> Self {
        let older = facts.iter().rev().skip(1).map(|fact| Older { signature: signature.shortened(fact.most_arguments), fact }).collect();

        let class = function_class(signature.name);

        Self { signature, fact: facts.last().copied(), class, older }
    }

    fn versions(&self) -> Versions {
        self.fact.map_or(Versions::ALL, |fact| fact.versions & self.signature.versions)
    }
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();

    TABLE.get_or_init(|| {
        let mut facts: HashMap<_, Vec<_>> = HashMap::new();
        FACTS.into_iter().chain(libraries::facts()).flatten().for_each(|fact| facts.entry(fact.name).or_default().push(fact));
        let lines = FUNCTIONS.lines().chain(METHODS.lines()).chain(libraries::signatures());
        let entries: Vec<_> = lines
            .filter_map(Signature::parse)
            .map(|signature| {
                let family = libraries::family(signature.name);

                Entry::of(signature, facts.get(family.as_str()).map_or(&[], Vec::as_slice))
            })
            .collect();
        let positions = entries.iter().enumerate().map(|(position, entry)| (entry.signature.name, position)).collect();

        Table { entries, positions }
    })
}

pub fn function(name: &str) -> Option<Function> {
    let table = table();
    let position = *table.positions.get(name.trim_start_matches('\\').to_ascii_lowercase().as_str())?;

    Some(Function { position, entry: &table.entries[position] })
}

pub fn method(class: &str, name: &str) -> Option<Function> {
    let class = libraries::shared_name(class.trim_start_matches('\\'));
    let own = function(&format!("{class}::{name}"));
    let is_library = libraries::has_class(class);
    let inherited = || {
        let is_known = |above: &&&str| !is_library || libraries::has_class(above) || classes::is_a(above, "Throwable");
        let above: Vec<_> = classes::above(class).iter().filter(is_known).filter_map(|above| function(&format!("{above}::{name}"))).collect();

        let has_known_effect = |function: &&Function| function.not_known().is_none();

        above.iter().find(|function| function.has_facts()).or_else(|| above.iter().find(has_known_effect)).or(above.first()).copied()
    };

    own.or_else(inherited)
}

pub fn function_of(row: &Row) -> Option<(Function, Option<usize>)> {
    let (position, written) = match row.number.checked_sub(FIRST_WRITTEN) {
        Some(number) => (number / MOST_WRITTEN, Some(number % MOST_WRITTEN)),
        None => (row.number.checked_sub(FIRST)?, None),
    };

    table().entries.get(position).map(|entry| (Function { position, entry }, written))
}

impl Function {
    pub fn name(self) -> &'static str {
        self.entry.signature.name
    }

    pub fn has_facts(self) -> bool {
        self.entry.fact.is_some()
    }

    pub fn not_known(self) -> Option<&'static str> {
        match (self.entry.fact, self.entry.class) {
            (None, Some(Class::NotKnown(reason))) => Some(reason),
            _ => None,
        }
    }

    pub fn is_of_library(self) -> bool {
        self.entry.signature.is_of_library()
    }

    pub fn has_receiver(self) -> bool {
        self.entry.signature.has_receiver()
    }

    pub fn parameters(self) -> &'static [Parameter] {
        &self.entry.signature.parameters
    }

    pub fn parameter(self, position: usize) -> Option<&'static Parameter> {
        self.entry.signature.parameter(position)
    }

    pub fn is_callback(self, position: usize, count: usize) -> bool {
        let is_declared = || self.parameter(position).is_some_and(|parameter| parameter.is_callback);

        self.entry.fact.map_or_else(is_declared, |fact| self.entry.signature.is_callback(fact, position, count))
    }

    pub fn row(self) -> Rc<Row> {
        row(FIRST + self.position, self.name().into())
    }

    pub fn written(self) -> Vec<(usize, Rc<Row>)> {
        let number = |position: usize| FIRST_WRITTEN + self.position * MOST_WRITTEN + position;

        self.entry.signature.written().map(|position| (position, row(number(position), self.name().into()))).collect()
    }

    pub fn versions(self) -> Versions {
        if self.has_facts() { self.entry.signature.versions } else { Versions::ALL }
    }

    pub fn effect(self, written_position: Option<usize>, operands: &[Content], versions: Versions) -> Effect {
        let own = |signature: &Signature, fact: Option<&Fact>| match written_position {
            Some(position) => written(signature, fact, self.entry.class, position, operands),
            None => effect(signature, fact, self.entry.class, operands),
        };
        let older = self.entry.older.iter().filter(|older| !(older.fact.versions & versions).is_empty()).map(|older| own(&older.signature, Some(older.fact)));
        let newest = (!(self.entry.versions() & versions).is_empty()).then(|| own(&self.entry.signature, self.entry.fact));
        let is_absent = !versions.without(self.versions()).is_empty() && written_position.is_none();

        older.chain(newest).chain(is_absent.then(absent)).reduce(joined).unwrap_or_else(|| Effect::pure(Content::default()))
    }
}

fn row(number: usize, name: twa_ir::graph::Name) -> Rc<Row> {
    let meaning = if &*name == ELEMENT_OF { Meaning::ElementOf } else { Meaning::Other };

    Rc::new(Row { number, name, meaning, fold: None, can_throw: true })
}

pub fn all() -> impl Iterator<Item = Function> {
    table().entries.iter().enumerate().map(|(position, entry)| Function { position, entry })
}

pub fn orphans() -> Vec<&'static str> {
    let used: Vec<_> = table().entries.iter().filter_map(|entry| entry.fact).map(|fact| fact.name).collect();

    FACTS.into_iter().chain(libraries::facts()).flatten().map(|fact| fact.name).filter(|name| !used.contains(name)).collect()
}
