use std::path::{Path, PathBuf};
use std::{env, fs};

const GENERATED_CLIENTS: &str = "GRPC";

fn main() {
    let sdk = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../../../src");
    println!("cargo::rerun-if-changed={}", sdk.display());
    let sdk = sdk.canonicalize().unwrap_or_else(|error| panic!("twa contains the classes of temporal/sdk, thus it needs {}: {error}", sdk.display()));
    let mut files = vec![];
    collect(&sdk, &mut files);
    files.sort();
    let row = |file: &PathBuf| format!("({:?}, include_str!({file:?})),", Path::new("vendor/temporal/sdk/src").join(file.strip_prefix(&sdk).unwrap()));
    let rows: String = files.iter().map(row).collect();

    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("sdk.rs"), format!("&[{rows}]")).unwrap();
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() && !path.ends_with(GENERATED_CLIENTS) {
            collect(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "php") {
            files.push(path);
        }
    }
}
