use super::Index;
use super::missing::Missing;
use super::path::plain;
use super::php;
use super::source::{Origin, Source};
use super::unit::Unit;
use crate::declaration::ClassDeclaration;
use crate::source::{Problem, compile};
use std::collections::HashSet;
use std::rc::Rc;
use twa_ir::graph::FunctionId;

const ANONYMOUS: char = '\0';

impl Index {
    pub(super) fn find(&self, name: &str) -> Result<Rc<ClassDeclaration>, Missing> {
        let unit = self.unit(&self.place(name)?)?;
        match &unit.named(name)[..] {
            [] => Err(Missing::Absent(name.into())),
            [declaration] => Ok((*declaration).clone()),
            several => Err(Missing::Repeated { name: name.into(), places: several.iter().map(|class| (class.path.clone(), class.line)).collect() }),
        }
    }

    pub fn function(&self, name: &str) -> Result<FunctionId, Missing> {
        let key = name.to_ascii_lowercase();
        let source = [self.listed(), self.outside(), self.embedded()].into_iter().find_map(|listing| listing.function(&key));
        let unit = self.unit(source.ok_or_else(|| Missing::Absent(name.into()))?)?;
        let found = unit.functions.iter().find(|(known, _)| known.eq_ignore_ascii_case(name));

        found.map(|(_, id)| *id).ok_or_else(|| Missing::Absent(name.into()))
    }

    pub fn is_always_found(&self, class: &str) -> bool {
        let name = class.trim_start_matches('\\');

        php::class(&name.to_ascii_lowercase()).is_some() || matches!(self.autoloaded(name), Ok(Some(_)))
    }

    pub fn is_loaded(&self, function: &str) -> bool {
        self.listed().function(&function.to_ascii_lowercase()).is_some()
    }

    pub(super) fn constant_places(&self, name: &str) -> Vec<Source> {
        let key = name.to_ascii_lowercase();
        let found = [self.listed(), self.outside(), self.embedded()].into_iter().map(|listing| listing.constant(&key));
        let mut paths = HashSet::new();

        found.flatten().filter(|source| paths.insert(source.path.clone())).collect()
    }

    fn place(&self, name: &str) -> Result<Source, Missing> {
        let key = name.to_ascii_lowercase();
        let absent = || Missing::Absent(name.into());
        if name.contains(ANONYMOUS) {
            return self.anonymous.borrow().get(name).cloned().ok_or_else(absent);
        }
        if let Some(source) = php::class(&key) {
            return Ok(source);
        }
        if let Some(source) = self.autoloaded(name)?.or_else(|| self.listed().class(&key).first().map(|source| (*source).clone())) {
            return Ok(source);
        }
        for sources in [self.outside().class(&key).into_iter().cloned().collect(), self.beside(name)] {
            match &sources[..] {
                [] => {}
                [source] => return Ok(source.clone()),
                several => return Err(self.repeated(name, several)),
            }
        }

        self.embedded().class(&key).first().map(|source| (*source).clone()).or_else(|| php::extension_class(&key)).ok_or_else(absent)
    }

    pub fn file(&self, path: &str) -> Result<Rc<Unit>, Missing> {
        let path = plain(&self.directory.join(path));
        let is_own = path.starts_with(&self.directory) && !path.starts_with(&self.autoload.vendor) && path.is_file();

        if is_own { self.unit(&self.source(&path, Origin::Project)) } else { Err(Missing::Absent(path.to_string_lossy().into())) }
    }

    fn autoloaded(&self, name: &str) -> Result<Option<Source>, Missing> {
        let Some((path, origin)) = self.autoload.file(name) else { return Ok(None) };
        let source = self.source(&path, origin);
        let has_class = !self.unit(&source)?.named(name).is_empty();

        Ok(has_class.then_some(source))
    }

    fn repeated(&self, name: &str, sources: &[Source]) -> Missing {
        let units = sources.iter().filter_map(|source| self.unit(source).ok());
        let places = units.flat_map(|unit| unit.named(name).into_iter().map(|class| (class.path.clone(), class.line)).collect::<Vec<_>>());

        Missing::Repeated { name: name.into(), places: places.collect() }
    }

    pub(super) fn is_installed(&self, name: &str) -> bool {
        self.autoload.file(name).is_some() || !self.listed().class(&name.to_ascii_lowercase()).is_empty()
    }

    pub fn unit(&self, source: &Source) -> Result<Rc<Unit>, Missing> {
        if let Some(known) = self.units.borrow().get(&source.path) {
            return known.clone();
        }
        let unit = self.read(source).map(Rc::new);
        if let Ok(unit) = &unit {
            let anonymous = unit.classes.iter().filter(|class| class.is_anonymous);
            self.anonymous.borrow_mut().extend(anonymous.map(|class| (class.name.clone(), source.clone())));
            if !unit.routines.is_empty() {
                self.by_first_routine.borrow_mut().insert(unit.routines.start, unit.clone());
            }
        }
        self.units.borrow_mut().insert(source.path.clone(), unit.clone());

        unit
    }

    fn read(&self, source: &Source) -> Result<Unit, Missing> {
        let unreadable =
            |line, reason: String, is_refused_by_php| Missing::Unreadable { path: source.path.clone(), line, reason: reason.into(), is_refused_by_php };
        let text = source.text.read().map_err(|error| unreadable(0, error.to_string(), false))?;
        let first = self.functions.borrow().len() as u32;
        let compiled = compile(&text, &source.path, first).map_err(|problem| match problem {
            Problem::Unknown(line, reason) => unreadable(line, reason, false),
            Problem::Fatal(line, reason) | Problem::Parse(line, reason) => unreadable(line, reason, true),
        })?;
        let unit = Unit::of(&compiled, source.path.clone(), source.origin.clone(), first);
        self.functions.borrow_mut().extend(compiled.functions.into_iter().map(Rc::new));

        Ok(unit)
    }
}
