use super::HEAD;
use super::kit::with_flow;
use twa_lint::checked;

fn not_checked(name: &str, members: &str) -> Vec<String> {
    let index = with_flow(&format!("not-checked-{name}"), &format!("{HEAD}{members}"));
    let classes = index.project_classes();
    let not_checked = classes.iter().filter_map(|class| checked(&index, class).err());

    not_checked.map(|own| format!("{}:{}: {own}", own.file, own.line)).collect()
}

#[test]
fn a_class_without_a_workflow_method_is_named() {
    let reason = "it has the workflow attribute and no workflow method";

    assert_eq!(not_checked("start", "function run() {} }"), [format!("src/Flow.php:1: The class Greetings\\Flow\\Flow is not checked: {reason}.")]);
}

#[test]
fn a_class_that_php_refuses_is_named() {
    let members = "#[WorkflowMethod]\nfunction run(): void { yield 1; } }";
    let reason = "Generator return type must be a supertype of Generator, void given";

    assert_eq!(not_checked("refused", members), [format!("src/Flow.php:3: The class Greetings\\Flow\\Flow is not checked: {reason}.")]);
}

#[test]
fn an_abstract_class_without_a_workflow_method_is_not_named() {
    let members = "#[WorkflowMethod] function run() {} }\n#[WorkflowInterface] abstract class Base {}";

    assert_eq!(not_checked("abstract", members), [""; 0]);
}

#[test]
fn a_class_without_the_workflow_attribute_is_not_named() {
    assert_eq!(not_checked("other", "#[WorkflowMethod] function run() {} }\nclass Other {}"), [""; 0]);
}
