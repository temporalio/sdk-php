use super::Project;
use crate::error::Result;
use crate::unlisted::Unlisted;
use std::collections::HashSet;
use std::path::PathBuf;

impl Project {
    pub(super) fn is_unlisted(&self, name: &str) -> bool {
        match self.find(name) {
            Ok(Some(class)) => self.unlisted().contains(&self.directory.join(&*class.file)),
            Ok(None) => false,
            Err(_) => !self.is_autoloaded(name),
        }
    }

    pub(super) fn unlisted(&self) -> &Unlisted {
        self.index.unlisted.get_or_init(|| {
            let listed: HashSet<_> = self.index.listed.iter().filter(|(_, is_own)| *is_own).map(|(path, _)| path.as_path()).collect();
            Unlisted::below(&self.directory, |path| listed.contains(path) || self.index.own.iter().any(|(_, root)| path.starts_with(root)))
        })
    }

    pub(super) fn outside(&self, name: &str) -> Result<Option<PathBuf>> {
        if self.is_autoloaded(name) { Ok(None) } else { self.unlisted().declaring(name, &self.directory) }
    }
}
