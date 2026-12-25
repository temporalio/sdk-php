mod access;
mod activity;
mod attributes;
mod classes;
mod composer;
mod constants;
mod files;
mod implementations;
mod listing;
mod methods;
mod missing;
mod nexus;
mod own;
mod own_texts;
mod parents;
mod php_classes;
mod properties;
mod registrations;
mod scope;
mod short_name;
mod static_writes;
#[cfg(test)]
mod tests;
mod unlisted_files;
mod workflow;
mod workflows;

use crate::ast::{At, Class, Function, Property};
use crate::error::{Error, Result};
use crate::lookup::Lookup;
use crate::unlisted::Unlisted;
use composer::{collect, list, read};
use implementations::Implementations;
use indexmap::IndexMap;
use listing::Listing;
use methods::Methods;
use serde_json::Value;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

pub use attributes::attribute;
pub use constants::{NOT_CONSTANT, has_late_constant};
pub(crate) use files::walk;
pub(crate) use parents::extends_itself;
pub use php_classes::is_built_in;
pub use short_name::short_name;
pub use workflow::{Workflow, is_dynamic_start};

const THROWABLE: &str = "Throwable";
const WORKFLOW_INTERFACE: &str = "Temporal\\Workflow\\WorkflowInterface";
const BUILT_IN: &[(&str, &str)] = &[
    (THROWABLE, "Stringable"),
    ("Iterator", "Traversable"),
    ("IteratorAggregate", "Traversable"),
    ("BackedEnum", "UnitEnum"),
    ("Exception", THROWABLE),
    ("Error", THROWABLE),
    ("ErrorException", "Exception"),
    ("JsonException", "Exception"),
    ("LogicException", "Exception"),
    ("RuntimeException", "Exception"),
    ("BadFunctionCallException", "LogicException"),
    ("BadMethodCallException", "BadFunctionCallException"),
    ("DomainException", "LogicException"),
    ("InvalidArgumentException", "LogicException"),
    ("LengthException", "LogicException"),
    ("OutOfRangeException", "LogicException"),
    ("OutOfBoundsException", "RuntimeException"),
    ("OverflowException", "RuntimeException"),
    ("RangeException", "RuntimeException"),
    ("UnderflowException", "RuntimeException"),
    ("UnexpectedValueException", "RuntimeException"),
    ("ArithmeticError", "Error"),
    ("DivisionByZeroError", "ArithmeticError"),
    ("AssertionError", "Error"),
    ("TypeError", "Error"),
    ("ArgumentCountError", "TypeError"),
    ("ValueError", "Error"),
    ("UnhandledMatchError", "Error"),
];
type Workflows = BTreeMap<String, (PathBuf, Option<Error>)>;
type OwnText<'a> = (Cow<'a, [u8]>, Option<PathBuf>);
type StaticWrites = Rc<Vec<StaticWrite>>;
type StaticWrite = (Option<String>, String, At);
type PropertyTable = Rc<IndexMap<String, Property>>;
type MethodTable = Rc<Methods>;

#[derive(Clone)]
pub struct Project {
    pub directory: PathBuf,
    index: Arc<ProjectIndex>,
    classes: Rc<RefCell<HashMap<String, Option<Rc<Class>>>>>,
    functions: Rc<RefCell<HashSet<String>>>,
    visiting: Rc<RefCell<Vec<String>>>,
    static_writes: Rc<RefCell<Option<StaticWrites>>>,
    property_tables: Rc<RefCell<HashMap<String, PropertyTable>>>,
    method_tables: Rc<RefCell<HashMap<String, MethodTable>>>,
    pub(crate) start_methods: Rc<RefCell<HashMap<String, Rc<Function>>>>,
    lookup: Lookup,
}

pub(crate) struct ProjectIndex {
    directory: PathBuf,
    roots: Vec<(String, PathBuf)>,
    own: Vec<(String, PathBuf)>,
    listed: Vec<(PathBuf, bool)>,
    unlisted: OnceLock<Unlisted>,
    listing: OnceLock<Listing>,
    workflows: OnceLock<Result<Workflows>>,
    implementations: OnceLock<Result<Implementations>>,
}

impl Project {
    pub fn open(directory: &Path) -> Result<Self> {
        if !directory.is_dir() {
            let state = if directory.exists() { "is a file" } else { "does not exist" };
            return Err(Error::Project(format!("The project directory {} {state}. Give the directory of a Composer project.", directory.display())));
        }
        let mut roots = vec![];
        let mut listed = vec![];
        let manifest = read(&directory.join("composer.json"))?;
        for key in ["autoload", "autoload-dev"] {
            collect(&manifest[key], directory, &mut roots);
            list(&manifest[key], directory, true, &mut listed);
        }
        let own = roots.clone();
        let composer = directory.join("vendor/composer");
        let path = composer.join("installed.json");
        let installed = if path.try_exists()? { read(&path)? } else { Value::Null };
        for package in installed["packages"].as_array().into_iter().flatten() {
            if let Some(path) = package["install-path"].as_str() {
                collect(&package["autoload"], &composer.join(path), &mut roots);
                list(&package["autoload"], &composer.join(path), false, &mut listed);
            }
        }
        roots.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));

        Ok(Self::from_index(Arc::new(ProjectIndex {
            directory: directory.to_path_buf(),
            roots,
            own,
            listed,
            unlisted: OnceLock::new(),
            listing: OnceLock::new(),
            workflows: OnceLock::new(),
            implementations: OnceLock::new(),
        })))
    }

    pub(crate) fn from_index(index: Arc<ProjectIndex>) -> Self {
        Self {
            directory: index.directory.clone(),
            index,
            classes: Rc::default(),
            functions: Rc::default(),
            visiting: Rc::default(),
            static_writes: Rc::default(),
            property_tables: Rc::default(),
            method_tables: Rc::default(),
            start_methods: Rc::default(),
            lookup: Lookup::default(),
        }
    }

    pub(crate) fn index(&self) -> Arc<ProjectIndex> {
        Arc::clone(&self.index)
    }
}
