use std::path::{Path, PathBuf};

fn sources(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());

    entries.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}

#[test]
fn the_front_and_the_graph_know_only_php() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = [folder.join("src"), folder.join("../twa-ir/src")].iter().flat_map(|folder| sources(folder)).collect::<Vec<_>>();
    let named: Vec<_> = files.iter().filter(|path| std::fs::read_to_string(path).unwrap().to_lowercase().contains("temporal")).collect();

    assert!(!files.is_empty());
    assert_eq!(named, Vec::<&PathBuf>::new());
}
