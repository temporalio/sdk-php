use std::path::{Path, PathBuf};

fn sources(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());

    entries.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}

#[test]
fn the_questions_the_checks_and_the_export_do_not_know_the_front() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files: Vec<_> = ["questions", "checks", "export"].iter().flat_map(|folder| sources(&source.join(folder))).collect();
    let named: Vec<_> = files.iter().filter(|path| std::fs::read_to_string(path).unwrap().contains("twa_php")).collect();

    assert!(!files.is_empty());
    assert_eq!(named, Vec::<&PathBuf>::new());
}
