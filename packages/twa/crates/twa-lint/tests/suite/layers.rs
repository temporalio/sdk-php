use std::fs;
use std::path::{Path, PathBuf};

const CRATES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

fn sources(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());

    entries.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}

fn naming(folder: &str, words: &[&str]) -> Vec<PathBuf> {
    let files = sources(&Path::new(CRATES).join(folder));
    let names = |path: &PathBuf| {
        let text = fs::read_to_string(path).unwrap();

        words.iter().any(|word| text.contains(word))
    };

    assert!(!files.is_empty());
    files.into_iter().filter(names).collect()
}

#[test]
fn a_rule_does_not_know_the_syntax_of_php() {
    assert_eq!(naming("twa-lint/src/rules", &["twa_php", "mago"]), Vec::<PathBuf>::new());
}

#[test]
fn the_graph_knows_no_language_and_no_sdk() {
    assert_eq!(naming("twa-ir/src", &["twa_php", "mago", "PHP", "Temporal", "temporal"]), Vec::<PathBuf>::new());
}

#[test]
fn the_front_does_not_know_the_sdk() {
    assert_eq!(naming("twa-php/src", &["twa_temporal", "twa_lint", "Temporal\\"]), Vec::<PathBuf>::new());
}

#[test]
fn the_meaning_of_the_sdk_does_not_know_the_rules() {
    assert_eq!(naming("twa-temporal/src", &["twa_lint", "lint", "TLA"]), Vec::<PathBuf>::new());
}
