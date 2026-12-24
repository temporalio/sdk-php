use std::collections::BTreeSet;
use std::path::Path;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

#[test]
fn each_method_of_the_facade_has_one_unit() {
    let facade = read("../../src/Workflow.php");
    let methods: BTreeSet<&str> = facade.split("public static function ").skip(1).filter_map(|text| text.split('(').next()).collect();
    let listed: BTreeSet<&str> = twa::covered().into_iter().map(|(name, _)| name).collect();

    assert_eq!(methods, listed);
    assert_eq!(methods.len(), twa::covered().len());
}

#[test]
fn the_document_of_the_model_has_the_table_of_the_units() {
    let rows: Vec<String> = twa::covered().iter().map(|(name, model)| format!("| `Workflow::{name}()` | {model} |")).collect();
    let document = read("docs/model.md");
    let shown: Vec<&str> = document.lines().filter(|line| line.starts_with("| `Workflow::")).collect();

    assert_eq!(shown, rows);
}
