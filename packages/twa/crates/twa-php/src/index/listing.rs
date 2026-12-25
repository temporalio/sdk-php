use super::declared::{Declared, declared};
use super::source::{Source, Text};
use crate::language::Setting;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Result;
use std::thread;
use twa_ir::graph::Name;

const READERS: usize = 4;
const STACK_SIZE: usize = 256 * 1024 * 1024;

#[derive(Default)]
pub struct Listing {
    sources: Vec<Source>,
    classes: HashMap<String, Vec<usize>>,
    functions: HashMap<String, usize>,
    constants: HashMap<String, Vec<usize>>,
    names: Vec<String>,
    removed: HashSet<Option<String>>,
    shared: HashMap<String, Vec<usize>>,
    aliases: HashMap<String, Option<String>>,
    settings: HashSet<Setting>,
    unread: Vec<(usize, String)>,
}

impl Listing {
    pub fn function_names(&self) -> BTreeSet<&str> {
        self.functions.keys().map(String::as_str).collect()
    }

    pub fn of(sources: Vec<Source>) -> Self {
        let mut listing = Self::default();
        let texts: Vec<_> = sources.iter().map(|source| source.text.clone()).collect();
        for (position, names) in read(&texts).into_iter().enumerate() {
            let names = names.unwrap_or_else(|error| {
                listing.unread.push((position, error.to_string()));

                Declared::default()
            });
            listing.removed.extend(names.removed);
            listing.aliases.extend(names.aliases.into_iter().map(|(alias, class)| (alias.to_ascii_lowercase(), class)));
            listing.settings.extend(names.settings);
            for class in names.classes {
                let files = listing.classes.entry(class.to_ascii_lowercase()).or_default();
                if files.is_empty() {
                    listing.names.push(class);
                }
                if files.last() != Some(&position) {
                    files.push(position);
                }
            }
            for function in names.functions {
                listing.functions.entry(function.to_ascii_lowercase()).or_insert(position);
            }
            for property in names.shared {
                let files = listing.shared.entry(property).or_default();
                if files.last() != Some(&position) {
                    files.push(position);
                }
            }
            for constant in names.constants {
                let files = listing.constants.entry(constant.to_ascii_lowercase()).or_default();
                if files.last() != Some(&position) {
                    files.push(position);
                }
            }
        }
        listing.sources = sources;

        listing
    }

    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }

    pub fn unread(&self) -> Vec<(Name, String)> {
        self.unread.iter().map(|(position, error)| (self.sources[*position].path.clone(), error.clone())).collect()
    }

    pub fn alias(&self, key: &str) -> Option<&Option<String>> {
        self.aliases.get(key)
    }

    pub fn removes(&self, field: &str) -> bool {
        self.removed.contains(&None) || self.removed.contains(&Some(field.to_owned()))
    }

    pub fn writes(&self, setting: Setting) -> bool {
        self.settings.contains(&setting)
    }

    pub fn shared(&self, property: &str) -> impl Iterator<Item = &Source> {
        self.shared.get(property).into_iter().flatten().map(|position| &self.sources[*position])
    }

    pub fn class(&self, key: &str) -> Vec<&Source> {
        self.classes.get(key).into_iter().flatten().map(|position| &self.sources[*position]).collect()
    }

    pub fn constant(&self, key: &str) -> Vec<Source> {
        self.constants.get(key).into_iter().flatten().map(|position| self.sources[*position].clone()).collect()
    }

    pub fn function(&self, key: &str) -> Option<&Source> {
        self.functions.get(key).map(|position| &self.sources[*position])
    }
}

fn read(texts: &[Text]) -> Vec<Result<Declared>> {
    let names = |text: &Text| text.read().map(|text| declared(text.into_owned()));
    thread::scope(|scope| {
        let parts = texts.chunks(texts.len().div_ceil(READERS).max(1));
        let start = |part| thread::Builder::new().stack_size(STACK_SIZE).spawn_scoped(scope, move || Vec::from_iter(<[Text]>::iter(part).map(names)));
        let readers: Vec<_> = parts.map(|part| start(part).expect("the system gives a thread")).collect();

        readers.into_iter().flat_map(|reader| reader.join().expect("the parser does not panic")).collect()
    })
}
