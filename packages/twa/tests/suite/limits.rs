use crate::kit::twa;
use std::path::Path;

#[test]
fn an_expression_of_five_thousand_terms_is_read() {
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join("terms");
    let terms = " . 'a'".repeat(4999);
    let source = format!(
        "<?php namespace Limits; use Temporal\\Workflow\\{{WorkflowInterface, WorkflowMethod}}; \
         #[WorkflowInterface] class Chain {{ #[WorkflowMethod] function run() {{ return 'a'{terms}; }} }}"
    );
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Limits\\": "src"}}}"#).unwrap();
    std::fs::write(project.join("src/Chain.php"), source).unwrap();

    assert_eq!(twa(&["lint", project.to_str().unwrap(), "Limits\\Chain"]).code, Some(0));
}
