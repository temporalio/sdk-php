use super::files::walk;
use super::{OwnText, Project};
use crate::error::{Result, read_file};
use std::borrow::Cow;
use std::collections::BTreeSet;

impl Project {
    pub(super) fn own_texts(&self) -> Result<Vec<OwnText<'_>>> {
        let vendor = self.directory.join("vendor");
        let mut paths = BTreeSet::new();
        for (_, root) in &self.index.own {
            paths.extend(walk(root)?.into_iter().filter(|path| !path.starts_with(&vendor) && path.extension().is_some_and(|ext| ext == "php")));
        }
        paths.extend(self.index.listed.iter().filter(|(path, is_own)| *is_own && !path.starts_with(&vendor)).map(|(path, _)| path.clone()));
        let mut files = Vec::new();
        for path in paths {
            files.push((Cow::Owned(read_file(&path)?), Some(path)));
        }
        files.extend(self.unlisted().texts().iter().map(|(path, text)| (Cow::Borrowed(text.as_slice()), Some(path.clone()))));

        Ok(files)
    }
}
