use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use twa_php::index::class::Class;
use twa_php::index::unit::Unit;
use twa_php::index::{Index, Library};

static COUNT: AtomicUsize = AtomicUsize::new(0);
const CLASSMAP: &str = r#"{"autoload": {"classmap": ["src"]}}"#;

pub struct Project {
    pub folder: PathBuf,
    index: Index,
}

pub fn write(folder: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

pub fn folder(files: &[(&str, &str)]) -> PathBuf {
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("twa-index-{}-{number}", std::process::id()));
    write(&folder, files);

    folder
}

pub fn project_with(files: &[(&str, &str)], libraries: Vec<Library>) -> Project {
    let folder = folder(files);
    let index = Index::open(&folder, libraries).unwrap_or_else(|error| panic!("{error}"));

    Project { folder, index }
}

pub fn project(files: &[(&str, &str)]) -> Project {
    project_with(files, vec![])
}

pub fn php(text: &str) -> Project {
    project(&[("composer.json", CLASSMAP), ("src/all.php", &format!("<?php\n{text}"))])
}

impl Project {
    pub fn found(&self, name: &str) -> Rc<Class> {
        self.class(name).unwrap_or_else(|missing| panic!("{missing}"))
    }

    pub fn unit_with(&self, name: &str) -> Rc<Unit> {
        self.unit_of(&self.found(name)).unwrap()
    }

    pub fn path(&self, name: &str) -> String {
        self.unit_with(name).path.to_string()
    }

    pub fn missing(&self, name: &str) -> String {
        match self.class(name) {
            Ok(class) => panic!("{} is in {}", class.name(), class.declaration.path),
            Err(missing) => missing.to_string(),
        }
    }
}

impl Deref for Project {
    type Target = Index;

    fn deref(&self) -> &Index {
        &self.index
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).unwrap();
    }
}
