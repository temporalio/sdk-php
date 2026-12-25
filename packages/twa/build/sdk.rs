use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

const GENERATED_CLIENTS: &str = "GRPC";

pub fn table() -> Vec<String> {
    let sdk = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../src");
    println!("cargo::rerun-if-changed={}", sdk.display());
    let sdk = sdk.canonicalize().unwrap_or_else(|error| panic!("twa contains the classes of temporal/sdk, thus it needs {}: {error}", sdk.display()));
    let mut classes = BTreeMap::new();
    collect(&sdk, "Temporal", &mut classes);
    let rows = classes.iter().map(|(class, file)| format!("({class:?}, include_str!({file:?})),"));

    ["&[".into()].into_iter().chain(rows).chain(["]".into()]).collect()
}

fn collect(directory: &Path, namespace: &str, classes: &mut BTreeMap<String, PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{namespace}\\{}", path.file_stem().unwrap().to_str().unwrap());
        if path.is_dir() && !path.ends_with(GENERATED_CLIENTS) {
            collect(&path, &name, classes);
        } else if path.extension().is_some_and(|extension| extension == "php") {
            classes.insert(name, path);
        }
    }
}
