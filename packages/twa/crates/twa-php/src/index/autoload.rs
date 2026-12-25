use super::files::php_files;
use super::path::plain;
use super::source::Origin;
use serde_json::Value;
use std::cmp::Reverse;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Psr4,
    Psr0,
}

pub struct Root {
    prefix: String,
    folder: PathBuf,
    style: Style,
    origin: Origin,
}

#[derive(Default)]
pub struct Autoload {
    pub vendor: PathBuf,
    pub listed: Vec<(PathBuf, Origin)>,
    roots: Vec<Root>,
}

impl Autoload {
    pub fn add(&mut self, section: &Value, folder: &Path, origin: &Origin) {
        for (key, style) in [("psr-4", Style::Psr4), ("psr-0", Style::Psr0)] {
            for (prefix, paths) in section[key].as_object().into_iter().flatten() {
                let paths = paths.as_array().map_or(std::slice::from_ref(paths), Vec::as_slice);
                let folders = paths.iter().filter_map(Value::as_str).map(|path| plain(&folder.join(path)));
                self.roots.extend(folders.map(|folder| Root { prefix: prefix.clone(), folder, style, origin: origin.clone() }));
            }
        }
        for key in ["classmap", "files"] {
            for path in section[key].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let files = php_files(&plain(&folder.join(path)), &|_| true);
                self.listed.extend(files.into_iter().map(|file| (file, origin.clone())));
            }
        }
    }

    pub fn sort(&mut self) {
        self.roots.sort_by_key(|root| (root.style == Style::Psr0, Reverse(root.prefix.len())));
    }

    pub fn project_folders(&self) -> impl Iterator<Item = &Path> {
        self.roots.iter().filter(|root| root.origin == Origin::Project).map(|root| &*root.folder)
    }

    pub fn file(&self, class: &str) -> Option<(PathBuf, Origin)> {
        self.roots.iter().find_map(|root| {
            let path = root.path(class)?;

            path.is_file().then(|| (path, root.origin.clone()))
        })
    }

    pub fn folders(&self, class: &str) -> Vec<(PathBuf, Origin)> {
        let folder = |root: &Root| Some((root.path(class)?.parent()?.to_path_buf(), root.origin.clone()));

        self.roots.iter().filter_map(folder).collect()
    }
}

impl Root {
    fn path(&self, class: &str) -> Option<PathBuf> {
        let rest = class.strip_prefix(&self.prefix)?;
        let relative = match self.style {
            Style::Psr4 => rest.replace('\\', "/"),
            Style::Psr0 => match class.rsplit_once('\\') {
                Some((namespace, name)) => format!("{}/{}", namespace.replace('\\', "/"), name.replace('_', "/")),
                None => class.replace('_', "/"),
            },
        };

        Some(self.folder.join(relative + ".php"))
    }
}
