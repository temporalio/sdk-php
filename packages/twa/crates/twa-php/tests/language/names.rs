use std::fs;
use std::path::Path;

fn sources(folder: &Path, all: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, all);
        } else {
            all.push_str(&fs::read_to_string(path).unwrap().to_lowercase());
        }
    }
}

#[test]
fn the_table_knows_nothing_of_the_domain() {
    let mut all = String::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);

    assert_eq!(all.matches("temporal").count(), 0);
    assert_eq!(all.matches("workflow").count(), 0);
}
