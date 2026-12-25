pub mod attribute;
mod autoload;
mod below;
mod beside;
mod claims;
pub mod class;
mod constants;
mod constraint;
mod declared;
pub mod definition;
mod evaluate;
mod files;
mod find;
pub(crate) mod fold;
mod interfaces;
mod library;
pub mod link;
mod listing;
pub mod manifest;
mod methods;
pub mod missing;
mod outside;
pub mod package;
mod path;
pub(crate) mod php;
mod properties;
pub mod scope;
mod shared;
pub mod source;
pub mod unit;
pub mod value;
pub mod world;

use crate::comment::Claims;
use crate::source::Function;
use crate::versions::Versions;
use autoload::Autoload;
use class::Class;
use listing::Listing;
use manifest::WrongManifest;
use missing::Missing;
use source::Source;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};
use unit::Unit;

pub use library::Library;
pub use shared::Change;

pub struct Index {
    directory: PathBuf,
    autoload: Autoload,
    libraries: Vec<Library>,
    versions: Versions,
    listed: OnceCell<Listing>,
    outside: OnceCell<Listing>,
    embedded: OnceCell<Listing>,
    functions: RefCell<Vec<Rc<Function>>>,
    units: RefCell<HashMap<Name, Result<Rc<Unit>, Missing>>>,
    by_first_routine: RefCell<BTreeMap<u32, Rc<Unit>>>,
    anonymous: RefCell<HashMap<Name, Source>>,
    folders: RefCell<HashMap<PathBuf, Rc<Listing>>>,
    classes: RefCell<HashMap<String, Result<Rc<Class>, Missing>>>,
    below: RefCell<HashMap<Name, Rc<[Name]>>>,
    linking: RefCell<Vec<String>>,
    evaluating: RefCell<Vec<(Name, Name)>>,
    claims: RefCell<HashMap<Name, Rc<Claims>>>,
}

impl Index {
    pub fn open(directory: &Path, libraries: Vec<Library>) -> Result<Self, WrongManifest> {
        let manifest = manifest::open(directory)?;

        Ok(Self {
            directory: path::plain(directory),
            autoload: manifest.autoload,
            libraries,
            versions: manifest.versions,
            listed: OnceCell::new(),
            outside: OnceCell::new(),
            embedded: OnceCell::new(),
            functions: RefCell::default(),
            units: RefCell::default(),
            by_first_routine: RefCell::default(),
            anonymous: RefCell::default(),
            folders: RefCell::default(),
            classes: RefCell::default(),
            below: RefCell::default(),
            linking: RefCell::default(),
            evaluating: RefCell::default(),
            claims: RefCell::default(),
        })
    }

    pub fn versions(&self) -> Versions {
        self.versions
    }

    pub fn routine(&self, id: FunctionId) -> Rc<Function> {
        self.functions.borrow()[id.0 as usize].clone()
    }

    pub fn routines(&self) -> Vec<Rc<Function>> {
        self.functions.borrow().clone()
    }

    pub fn units(&self) -> Vec<Rc<Unit>> {
        self.units.borrow().values().filter_map(|unit| unit.clone().ok()).collect()
    }

    pub fn unit_of(&self, class: &Class) -> Option<Rc<Unit>> {
        self.units.borrow().get(&class.declaration.path)?.clone().ok()
    }

    pub fn unit_with(&self, function: FunctionId) -> Option<Rc<Unit>> {
        let units = self.by_first_routine.borrow();
        let (_, unit) = units.range(..=function.0).next_back()?;

        unit.routines.contains(&function.0).then(|| unit.clone())
    }

    fn listed(&self) -> &Listing {
        self.listed.get_or_init(|| Listing::of(self.autoload.listed.iter().map(|(path, origin)| self.source(path, origin.clone())).collect()))
    }

    fn embedded(&self) -> &Listing {
        self.embedded.get_or_init(|| {
            let is_used = |library: &&Library| !self.is_installed(library.absent);

            Listing::of(self.libraries.iter().filter(is_used).flat_map(Library::sources).collect())
        })
    }

    fn source(&self, path: &Path, origin: source::Origin) -> Source {
        let title = path.strip_prefix(&self.directory).unwrap_or(path).to_string_lossy().as_ref().into();

        Source { path: title, text: source::Text::File(path.into()), origin }
    }
}
