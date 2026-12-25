use super::Project;
use crate::ast::At;
use crate::error::{Error, Result};
use crate::parser;
use crate::types::WORKFLOW;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

#[derive(Default)]
pub(super) struct Listing {
    pub(super) files: HashMap<String, PathBuf>,
    pub(super) own: HashSet<String>,
    pub(super) functions: HashSet<String>,
    conditional_functions: HashSet<String>,
}

impl Project {
    pub(super) fn listing(&self) -> &Listing {
        self.index.listing.get_or_init(|| listing(&self.index.listed, &self.directory))
    }

    pub(super) fn loads(&self, name: &str, file: &Path) -> bool {
        let same = |other: &Path| other.canonicalize().ok().is_some_and(|other| file.canonicalize().is_ok_and(|file| file == other));

        self.locate(name).is_some_and(|(_, located)| same(&located))
            || self.listing().files.get(&name.to_ascii_lowercase()).is_some_and(|listed| same(listed))
            || self.outside(name).is_ok_and(|found| found.is_some_and(|found| same(&found)))
    }

    pub(super) fn read_listed(&self, path: &Path) {
        let Ok((classes, _)) = parser::parse(path, &self.directory) else {
            return;
        };
        let files = &self.listing().files;
        for class in classes
            .into_iter()
            .filter(|class| class.name.contains(parser::ANONYMOUS) || files.get(&class.name.to_ascii_lowercase()).is_some_and(|first| first == path))
        {
            self.classes.borrow_mut().entry(class.name.to_ascii_lowercase()).or_insert_with(|| Some(Rc::new(class)));
        }
    }

    pub fn function(&self, at: &At, name: &str, fallback: Option<&str>) -> Result<String> {
        let listed = &self.listing().functions;
        let functions = self.functions.borrow();
        let defined = |name: &&str| listed.contains(&name.to_ascii_lowercase()) || functions.contains(&name.to_ascii_lowercase());
        if let Some(defined) = [Some(name), fallback].into_iter().flatten().find(defined) {
            return Err(Error::at(at, format!("Unsupported call of the user function {defined}()")));
        }

        Ok(fallback.unwrap_or(name).to_ascii_lowercase())
    }

    pub fn is_in_the_sdk(&self, at: &At) -> Result<bool> {
        let facade = self.find(WORKFLOW)?;

        Ok(facade.as_ref().and_then(|facade| Path::new(&*facade.file).parent()).is_some_and(|sources| Path::new(&*at.file).starts_with(sources)))
    }

    pub fn has_conditional_function(&self, name: &str) -> bool {
        self.listing().conditional_functions.contains(name)
    }
}

pub(super) fn listing(listed: &[(PathBuf, bool)], directory: &Path) -> Listing {
    let mut listing = Listing::default();
    let declared = |(path, _): &(PathBuf, bool)| {
        let (classes, functions) = parser::parse(path, directory).unwrap_or_default();
        (classes.iter().map(|class| class.name.to_ascii_lowercase()).collect::<Vec<_>>(), functions)
    };
    let threads = thread::available_parallelism().map_or(1, |count| count.get());
    thread::scope(|scope| {
        let parts: Vec<_> =
            listed.chunks(listed.len().div_ceil(threads).max(1)).map(|part| (part, scope.spawn(|| part.iter().map(declared).collect::<Vec<_>>()))).collect();
        for (part, thread) in parts {
            for ((path, is_own), (classes, functions)) in part.iter().zip(thread.join().unwrap()) {
                listing.functions.extend(functions.listed);
                if *is_own {
                    listing.conditional_functions.extend(functions.conditional);
                }
                for key in classes {
                    if *is_own {
                        listing.own.insert(key.clone());
                    }
                    listing.files.entry(key).or_insert_with(|| path.clone());
                }
            }
        }
    });

    listing
}
