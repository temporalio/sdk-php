use super::Project;
use super::php_classes::is_built_in;
use crate::ast::Class;
use crate::error::{Error, Result};
use crate::library;
use crate::library::LIBRARY;
use crate::own_sdk::Source;
use crate::own_sdk::own_source;
use crate::parser;
use std::path::PathBuf;
use std::rc::Rc;

impl Project {
    pub fn class(&self, name: &str) -> Result<Rc<Class>> {
        self.find(name)?.ok_or_else(|| Error::Project(format!("The class {name} does not exist.")))
    }

    pub fn find(&self, name: &str) -> Result<Option<Rc<Class>>> {
        if is_built_in(name) {
            return Ok(None);
        }
        let key = name.to_ascii_lowercase();
        if let Some(class) = self.classes.borrow().get(&key) {
            return readable(class.clone());
        }
        let source = match name {
            LIBRARY => Some((vec![library::loops()], parser::Functions::default())),
            _ => match self.locate(name) {
                Some((_, path)) => Some(parser::parse(&path, &self.directory)?),
                None => self
                    .own_source(name)
                    .map(|source| parser::parse_text(source.text.into(), &self.directory.join(source.path), &self.directory))
                    .transpose()?,
            },
        };
        if let Some((classes, functions)) = source {
            self.functions.borrow_mut().extend(functions.listed);
            for class in classes {
                self.classes.borrow_mut().insert(class.name.to_ascii_lowercase(), Some(Rc::new(class)));
            }
        }
        if !self.classes.borrow().contains_key(&key)
            && let Some(path) = self.listing().files.get(&key)
        {
            self.read_listed(path);
        }
        if !self.classes.borrow().contains_key(&key)
            && let Some(path) = self.outside(name)?
        {
            let (classes, functions) = parser::parse(&path, &self.directory)?;
            self.functions.borrow_mut().extend(functions.listed);
            for class in classes.into_iter().filter(|class| !self.is_autoloaded(&class.name)) {
                self.classes.borrow_mut().insert(class.name.to_ascii_lowercase(), Some(Rc::new(class)));
            }
        }

        readable(self.classes.borrow_mut().entry(key).or_insert(None).clone())
    }

    pub fn exists(&self, name: &str) -> Result<bool> {
        Ok(is_built_in(name) || self.find(name)?.is_some())
    }

    pub fn path(&self, name: &str) -> Result<Option<PathBuf>> {
        self.autoloaded(name).map_or_else(|| self.outside(name), |path| Ok(Some(path)))
    }

    pub fn own_source(&self, name: &str) -> Option<Source> {
        own_source(name, |sign| !matches!(self.path(sign), Ok(None)))
    }
}

fn readable(class: Option<Rc<Class>>) -> Result<Option<Rc<Class>>> {
    match class.as_ref().and_then(|class| class.invalid.as_ref()) {
        Some(at) => Err(Error::at(at, format!("Unsupported {}", parser::NOT_UTF8))),
        None => Ok(class),
    }
}
