use super::lint;

const INIT: &str = "#[Workflow\\WorkflowInit]";

#[test]
fn an_object_that_the_workflow_method_does_not_declare_is_found() {
    let members = format!("{INIT}\nfunction __construct(Order $order) {{}}\n#[WorkflowMethod] function run() {{}} }} class Order {{}}");

    assert_eq!(lint("init-object", &members), ["3: undeclared input $order"]);
}

#[test]
fn an_object_that_the_workflow_method_declares_is_permitted() {
    let members = format!("{INIT} function __construct(Order $order) {{}} #[WorkflowMethod] function run(Order $order) {{}} }} class Order {{}}");

    assert_eq!(lint("init-declared", &members), [""; 0]);
}

#[test]
fn a_text_that_the_workflow_method_does_not_declare_is_permitted() {
    let members = format!("{INIT} function __construct(string $own) {{}} #[WorkflowMethod] function run() {{}} }}");

    assert_eq!(lint("init-text", &members), [""; 0]);
}

#[test]
fn a_constructor_without_the_attribute_is_permitted() {
    let members = "function __construct(Order $order) {} #[WorkflowMethod] function run() {} } class Order {}";

    assert_eq!(lint("init-absent", members), [""; 0]);
}
