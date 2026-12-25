use crate::error::Result;
use crate::project::Project;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct PropertyReads {
    names: RefCell<HashSet<String>>,
    varied: RefCell<HashMap<String, Vec<String>>>,
}

impl PropertyReads {
    pub fn note(&self, name: &str) {
        if !self.names.borrow().contains(name) {
            self.names.borrow_mut().insert(name.into());
        }
    }

    pub fn vary(&self, project: &Project, class: &str) -> Result<Vec<String>> {
        let read = self.read(project, class)?;
        self.varied.borrow_mut().entry(class.into()).or_insert_with(|| read.clone());

        Ok(read)
    }

    pub fn is_stale(&self, project: &Project) -> bool {
        self.varied.borrow_mut().drain().any(|(class, used)| self.read(project, &class).is_ok_and(|read| read != used))
    }

    fn read(&self, project: &Project, class: &str) -> Result<Vec<String>> {
        let public = project.properties(class)?.into_iter().filter(|property| property.is_public);

        Ok(public.map(|property| property.name).filter(|name| self.names.borrow().contains(name)).collect())
    }
}
