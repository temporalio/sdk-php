use super::HEAD;
use crate::sdk::model::with_flow;
use serde_json::json;
use twa_model::lint::{ProjectReport, lint_project};

fn report(name: &str, members: &str) -> ProjectReport {
    lint_project(&with_flow(&format!("not-read-{name}"), &format!("{HEAD}{members}")))
}

fn not_read(name: &str, members: &str) -> Vec<String> {
    report(name, members).not_read.iter().map(ToString::to_string).collect()
}

#[test]
fn a_body_that_a_package_calls_is_in_the_list() {
    let members = "#[WorkflowMethod] function run() {\nnew \\Ramsey\\Uuid\\Type\\Integer('1'); } }";

    assert_eq!(not_read("package", members), ["the body of Ramsey\\Uuid\\Type\\Integer::prepareValue in the package ramsey/uuid: src/Flow.php:3"]);
}

#[test]
fn a_method_of_an_object_that_is_not_known_is_in_the_list() {
    let members = "#[WorkflowMethod] function run(object $own) {\n$own->store(); } }";

    assert_eq!(not_read("object", members), ["the method store of an object that is not known: src/Flow.php:3"]);
}

#[test]
fn a_class_that_is_absent_is_in_the_list() {
    let members = "#[WorkflowMethod] function run() {\nAbsent::store(); } }";

    assert_eq!(not_read("class", members), ["the class absent: Greetings\\Flow\\Absent: src/Flow.php:3"]);
}

#[test]
fn a_call_with_two_places_has_one_line() {
    let members = "#[WorkflowMethod] function run() {\nabsent();\nabsent(); } }";

    assert_eq!(not_read("places", members), ["the function Greetings\\Flow\\absent: src/Flow.php:3 and 1 more"]);
}

#[test]
fn a_call_on_the_result_of_a_call_that_is_not_read_belongs_to_the_cause() {
    let members = "#[WorkflowMethod] function run() {\n$own = absent();\n$own->first()->second(); } }";

    assert_eq!(not_read("cause", members), ["the function Greetings\\Flow\\absent: src/Flow.php:3, 2 calls on its result"]);
}

#[test]
fn the_cause_is_found_through_a_parameter_with_a_type() {
    let members = "#[WorkflowMethod] function run() {\n$this->store(absent()); }\nfunction store(object $own) { $own->store(); } }";

    assert_eq!(not_read("parameter", members), ["the function Greetings\\Flow\\absent: src/Flow.php:3, 1 call on its result"]);
}

#[test]
fn the_cause_is_found_through_a_wait() {
    let members = "#[WorkflowMethod] function run() {\n$own = yield absent();\n$own->store(); } }";

    assert_eq!(not_read("wait", members), ["the function Greetings\\Flow\\absent: src/Flow.php:3, 1 call on its result"]);
}

#[test]
fn an_object_from_an_activity_has_the_name_of_the_activity() {
    let members = "#[WorkflowMethod] function run() {\n$own = yield Workflow::executeActivity('load');\n$own->store(); } }";

    assert_eq!(not_read("activity", members), ["an object from the result or the failure of the activity load: src/Flow.php:3, 1 call on its result"]);
}

#[test]
fn a_call_of_a_stub_is_not_in_the_list() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::newUntypedActivityStub()->execute('load'); } }";

    assert_eq!(not_read("stub", members), [""; 0]);
}

#[test]
fn a_logger_of_the_sdk_is_not_in_the_list() {
    assert_eq!(not_read("logger", "#[WorkflowMethod] function run() { Workflow::getLogger()->info('text'); } }"), [""; 0]);
}

#[test]
fn a_function_of_php_is_not_in_the_list() {
    assert_eq!(not_read("language", "#[WorkflowMethod] function run(string $own) { return trim($own); } }"), [""; 0]);
}

#[test]
fn the_text_has_one_head_for_all_calls() {
    let text = report("text", "#[WorkflowMethod] function run() {\nabsent();\nother(); } }").to_string();

    assert_eq!(
        text,
        "Not read: 2. The findings do not contain an effect of these calls.\n  \
         the function Greetings\\Flow\\absent: src/Flow.php:3\n  the function Greetings\\Flow\\other: src/Flow.php:4\n"
    );
}

#[test]
fn the_json_has_each_place_and_each_call() {
    let report = report("json", "#[WorkflowMethod] function run() {\n$own = absent();\n$own->first();\n$own->first(); } }").json();
    let place = |line: u32| json!({"file": "src/Flow.php", "line": line});
    let calls = json!([{"call": "the method first of an object that is not known", "places": [place(4), place(5)]}]);

    assert_eq!(report["not_read"], json!([{"cause": "the function Greetings\\Flow\\absent", "places": [place(3)], "calls": calls}]));
}

#[test]
fn a_call_of_a_stub_with_a_class_that_is_absent_is_in_the_list() {
    let members = "#[WorkflowMethod] function run() {\nyield Workflow::newActivityStub('Absent')->send(); } }";

    assert_eq!(not_read("absent-stub", members), ["the method send of a stub that is not known: src/Flow.php:3"]);
}
