use super::Project;
use super::php_classes::is_built_in;
use crate::error::Result;
use crate::prelude::PRELUDE;
use std::path::PathBuf;

impl Project {
    pub fn is_own(&self, name: &str) -> bool {
        if is_built_in(name) {
            return false;
        }
        if name == PRELUDE {
            return true;
        }
        match self.locate(name) {
            Some((root, _)) => self.index.own.contains(&self.index.roots[root]),
            None => self.listing().own.contains(&name.to_ascii_lowercase()) || self.is_loaded_from_own_file(name) || self.is_unlisted(name),
        }
    }

    fn is_loaded_from_own_file(&self, name: &str) -> bool {
        let classes = self.classes.borrow();
        let Some(Some(class)) = classes.get(&name.to_ascii_lowercase()) else {
            return false;
        };
        let path = self.directory.join(&*class.file);

        self.index.own.iter().any(|(_, root)| path.starts_with(root))
    }

    pub fn own_path(&self, name: &str) -> Result<Option<PathBuf>> {
        Ok(self.path(name)?.filter(|_| self.is_own(name)))
    }
}
