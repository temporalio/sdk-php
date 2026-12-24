use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn package() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).into()
}

fn sources(directory: &Path) -> Vec<String> {
    let mut texts = vec![];
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => texts.extend(sources(&path)),
            false => texts.push(std::fs::read_to_string(&path).unwrap()),
        }
    }

    texts
}

#[test]
fn sources_start_no_php() {
    let texts = sources(&package().join("src"));
    let programs: BTreeSet<&str> = texts.iter().flat_map(|text| text.split("Command::new(").skip(1)).map(|call| call.split(')').next().unwrap()).collect();

    assert_eq!(programs, BTreeSet::from(["\"everystate\"", "\"git\"", "\"tar\"", "std::env::current_exe("]));
}

#[test]
fn oracle_is_not_a_default_feature() {
    let manifest = std::fs::read_to_string(package().join("Cargo.toml")).unwrap();
    let features = manifest.split_once("[features]\n").unwrap().1.split_once("\n\n").unwrap().0;

    assert_eq!(features, "oracle = []");
}
