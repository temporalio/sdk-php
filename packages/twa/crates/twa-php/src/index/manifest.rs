use super::autoload::Autoload;
use super::constraint;
use super::package::Package;
use super::source::Origin;
use crate::versions::Versions;
use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Debug, PartialEq)]
pub struct WrongManifest {
    pub path: PathBuf,
    pub reason: String,
}

pub struct Manifest {
    pub autoload: Autoload,
    pub versions: Versions,
}

impl fmt::Display for WrongManifest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path.display(), self.reason)
    }
}

pub fn open(directory: &Path) -> Result<Manifest, WrongManifest> {
    let manifest = read(&directory.join("composer.json"))?;

    Ok(Manifest { autoload: autoload(&manifest, directory)?, versions: versions(&manifest) })
}

fn versions(manifest: &Value) -> Versions {
    manifest["require"]["php"].as_str().and_then(constraint::versions).unwrap_or(Versions::ALL)
}

fn autoload(manifest: &Value, directory: &Path) -> Result<Autoload, WrongManifest> {
    let mut autoload = Autoload::default();
    for key in ["autoload", "autoload-dev"] {
        autoload.add(&manifest[key], directory, &Origin::Project);
    }
    let vendor = directory.join(manifest["config"]["vendor-dir"].as_str().unwrap_or("vendor"));
    let path = vendor.join("composer/installed.json");
    if path.exists() {
        let installed = read(&path)?;
        let packages = installed["packages"].as_array().or(installed.as_array());
        for package in packages.into_iter().flatten() {
            autoload.add(&package["autoload"], &folder(package, &vendor), &Origin::Package(Rc::new(described(package))));
        }
    }
    autoload.vendor = vendor;
    autoload.sort();

    Ok(autoload)
}

fn read(path: &Path) -> Result<Value, WrongManifest> {
    let wrong = |reason: String| WrongManifest { path: path.into(), reason };
    let content = std::fs::read(path).map_err(|error| wrong(error.to_string()))?;

    serde_json::from_slice(&content).map_err(|error| wrong(error.to_string()))
}

fn folder(package: &Value, vendor: &Path) -> PathBuf {
    match package["install-path"].as_str() {
        Some(path) => vendor.join("composer").join(path),
        None => vendor.join(package["name"].as_str().unwrap_or_default()),
    }
}

fn described(package: &Value) -> Package {
    let requires = package["require"].as_object().into_iter().flat_map(|requires| requires.keys());

    Package { name: package["name"].as_str().unwrap_or_default().into(), requires: requires.map(|name| name.as_str().into()).collect() }
}
