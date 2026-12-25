use crate::kit::index;
use twa_temporal::workflow::Workflow;

const TWO_DECLARATIONS: &str = "<?php namespace Example; use Temporal\\Workflow\\{WorkflowInterface, WorkflowMethod};
#[WorkflowInterface] interface Once { #[WorkflowMethod] function run(); }
if (\\PHP_VERSION_ID >= 80400) {
class Plain {}
#[WorkflowInterface] class Signed {}
class Flow implements Once {}
} else {
class Plain {}
#[WorkflowInterface] class Signed {}
class Flow implements Once {}
}";

fn missing(class: &str) -> Option<String> {
    let manifest = r#"{"autoload": {"classmap": ["src"]}}"#;
    let index = index(&format!("two-declarations-{class}"), &[("composer.json", manifest), ("src/two.php", TWO_DECLARATIONS)]);

    Workflow::of(&index, &format!("Example\\{class}")).err().map(|missing| missing.to_string())
}

#[test]
fn a_class_without_the_attribute_can_have_two_declarations() {
    assert_eq!(missing("Plain"), None);
}

#[test]
fn a_class_with_the_attribute_has_one_declaration() {
    assert_eq!(missing("Signed").unwrap(), "repeated: Example\\Signed in src/two.php:5, src/two.php:9");
}

#[test]
fn a_class_with_the_interface_of_a_workflow_has_one_declaration() {
    assert_eq!(missing("Flow").unwrap(), "repeated: Example\\Flow in src/two.php:6, src/two.php:10");
}
