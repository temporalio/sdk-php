use super::Project;
use super::files::scan;
use crate::error::{Error, Result, nested_json};
use serde_json::Value;
use std::path::{Path, PathBuf};

impl Project {
    pub(super) fn locate(&self, name: &str) -> Option<(usize, PathBuf)> {
        self.lookup.find(&self.index.roots, name)
    }

    fn has_own_prefix(&self, name: &str) -> bool {
        self.index.own.iter().any(|(prefix, _)| name.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix)))
    }

    pub(super) fn is_autoloaded(&self, name: &str) -> bool {
        self.has_own_prefix(name) || self.autoloaded(name).is_some()
    }

    pub(super) fn autoloaded(&self, name: &str) -> Option<PathBuf> {
        self.locate(name).map(|(_, path)| path).or_else(|| self.listing().files.get(&name.to_ascii_lowercase()).cloned())
    }
}

pub(super) fn read(path: &Path) -> Result<Value> {
    let error = |reason: String| Error::Project(format!("Unable to read {}: {reason}.", path.display()));
    let content = std::fs::read(path).map_err(|reason| error(reason.to_string()))?;

    serde_json::from_slice(&content).map_err(|reason| {
        nested_json(&reason, &format!("The file {}", path.display())).unwrap_or_else(|| {
            Error::Project(format!("The file {} is not valid JSON at line {}, column {}. Correct the JSON.", path.display(), reason.line(), reason.column()))
        })
    })
}

pub(super) fn collect(autoload: &Value, directory: &Path, roots: &mut Vec<(String, PathBuf)>) {
    for (prefix, paths) in autoload["psr-4"].as_object().into_iter().flatten() {
        let paths = paths.as_array().cloned().unwrap_or_else(|| vec![paths.clone()]);
        roots.extend(paths.iter().filter_map(Value::as_str).map(|path| (prefix.clone(), directory.join(path))));
    }
}

pub(super) fn list(autoload: &Value, directory: &Path, is_own: bool, files: &mut Vec<(PathBuf, bool)>) {
    for path in ["classmap", "files"].iter().flat_map(|key| autoload[key].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        scan(&directory.join(path), is_own, files);
    }
}
