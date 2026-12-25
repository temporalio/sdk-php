use super::source::Source;
use foldhash::{HashMap, HashSet};
use mago_database::file::{File, FileId};
use serde_json::Value;

pub const PROJECT: &str = "composer.json";
pub const INSTALLED: &str = "vendor/composer/installed.json";

const FOLDER_OF_INSTALLED: &str = "vendor/composer";
const EXCLUDED: &str = "exclude-from-classmap";

#[derive(Default)]
pub struct Development {
    files: HashSet<FileId>,
}

impl Development {
    pub fn new(composer: &[Source], files: &[File]) -> Self {
        let read = |name: &str| {
            let source = composer.iter().find(|source| source.name == name)?;
            serde_json::from_slice::<Value>(&source.text).ok()
        };
        let Some((project, installed)) = read(PROJECT).zip(read(INSTALLED)) else {
            return Self::default();
        };
        let tests = Autoload::new("", &project["autoload-dev"]);
        let packages = packages(&installed);
        let is_development = |file: &&File| {
            let name = String::from_utf8_lossy(&file.name);
            match folders_of(&name).find_map(|folder| packages.get(folder)) {
                Some(Package::Development) => true,
                Some(Package::Production(autoload)) => !autoload.has(&name),
                None => tests.has(&name),
            }
        };
        let files = files.iter().filter(is_development);
        Self {
            files: files.map(|file| file.id).collect(),
        }
    }

    pub fn has(&self, file: FileId) -> bool {
        self.files.contains(&file)
    }
}

enum Package {
    Production(Autoload),
    Development,
}

fn packages(installed: &Value) -> HashMap<String, Package> {
    let of_development = texts(&installed["dev-package-names"]);
    let packages = installed["packages"].as_array().into_iter().flatten();
    let package = |package: &Value| {
        let folder = joined(FOLDER_OF_INSTALLED, package["install-path"].as_str()?);
        let is_development = of_development.contains(&package["name"].as_str()?);
        let package = if is_development {
            Package::Development
        } else {
            Package::Production(Autoload::new(&folder, &package["autoload"]))
        };
        Some((folder, package))
    };
    packages.filter_map(package).collect()
}

struct Autoload {
    included: Vec<String>,
    excluded: Vec<String>,
}

impl Autoload {
    fn new(folder: &str, rules: &Value) -> Self {
        let paths = |is_wanted: fn(&str) -> bool| {
            let rules = rules.as_object().into_iter().flatten();
            let rules = rules.filter(|(kind, _)| is_wanted(kind));
            let paths = rules.flat_map(|(_, paths)| texts(paths));
            paths.map(|path| joined(folder, path)).collect()
        };
        Self {
            included: paths(|kind| kind != EXCLUDED),
            excluded: paths(|kind| kind == EXCLUDED),
        }
    }

    fn has(&self, name: &str) -> bool {
        let has = |paths: &[String]| paths.iter().any(|path| is_under(name, path));
        has(&self.included) && !has(&self.excluded)
    }
}

fn texts(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(values) => values.iter().flat_map(texts).collect(),
        Value::Object(values) => values.values().flat_map(texts).collect(),
        _ => vec![],
    }
}

fn joined(folder: &str, path: &str) -> String {
    let mut parts = vec![];
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn is_under(name: &str, path: &str) -> bool {
    path.is_empty()
        || name
            .strip_prefix(path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn folders_of(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| {
        name.rsplit_once('/').map(|(folder, _)| folder)
    })
    .skip(1)
}
