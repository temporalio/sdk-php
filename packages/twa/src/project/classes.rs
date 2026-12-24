use super::Project;
use super::php_classes::is_built_in;
use crate::ast::Class;
use crate::error::{Error, Result};
use crate::parser;
use crate::prelude::{self, PRELUDE};
use std::path::{Path, PathBuf};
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
            PRELUDE => Some(parser::parse_text(prelude::SOURCE.into(), Path::new(prelude::PRELUDE_FILE), &self.directory)?),
            _ => self.locate(name).map(|(_, path)| parser::parse(&path, &self.directory)).transpose()?,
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
}

fn readable(class: Option<Rc<Class>>) -> Result<Option<Rc<Class>>> {
    match class.as_ref().and_then(|class| class.invalid.as_ref()) {
        Some(at) => Err(Error::at(at, format!("Unsupported {}", parser::NOT_UTF8))),
        None => Ok(class),
    }
}
