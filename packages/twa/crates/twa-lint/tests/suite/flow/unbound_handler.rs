use super::lint;

#[test]
fn a_method_of_another_object_is_not_bound() {
    let members = "#[WorkflowMethod] function run() {\nWorkflow::registerSignal('add', [new Basket, 'add']); yield Workflow::timer(1); } }\nclass Basket { function add() {} }";

    assert_eq!(lint("foreign", members), ["3: unbound handler Greetings\\Flow\\Basket::add()"]);
}

#[test]
fn a_method_of_the_workflow_is_bound() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerSignal('add', [$this, 'add']); yield Workflow::timer(1); } function add() {} }";

    assert_eq!(lint("own-method", members), [""; 0]);
}

#[test]
fn a_dynamic_handler_is_not_bound_by_the_sdk() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerDynamicSignal([new Basket, 'add']); yield Workflow::timer(1); } }\nclass Basket { function add($name, $values) {} }";

    assert_eq!(lint("dynamic", members), [""; 0]);
}

#[test]
fn a_static_method_of_another_class_is_not_bound() {
    let members = "#[WorkflowMethod] function run() {\nWorkflow::registerQuery('status', Basket::status(...)); yield Workflow::timer(1); } }\nclass Basket { static function status() { return 1; } }";

    assert_eq!(lint("foreign-static", members), ["3: unbound handler Greetings\\Flow\\Basket::status()"]);
}

#[test]
fn a_static_method_of_the_workflow_is_bound() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerQuery('status', self::status(...)); yield Workflow::timer(1); } static function status() { return 1; } }";

    assert_eq!(lint("own-static", members), [""; 0]);
}

#[test]
fn a_closure_that_a_parent_class_makes_is_bound() {
    let head = "abstract class Base { protected function listen() { Workflow::registerSignal('add', function () {}); } }";
    let members = format!(
        "#[WorkflowMethod] function run() {{ (new Child)->listen(); yield Workflow::timer(1); }} }} {head} class Child extends Base {{ function listen() {{ parent::listen(); }} }}"
    );

    assert_eq!(lint("parent-closure", &members), [""; 0]);
}
