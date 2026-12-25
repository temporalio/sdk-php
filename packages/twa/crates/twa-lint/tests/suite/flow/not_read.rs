use super::kit::{with_flow, with_package};
use super::{HEAD, report};
use std::collections::BTreeSet;
use twa_lint::{NotRead, Report};

fn not_read(name: &str, members: &str) -> Vec<String> {
    each(&report(&with_flow(&format!("not-read-{name}"), &format!("{HEAD}{members}"))))
}

fn each(report: &Report) -> Vec<String> {
    report.not_read.iter().map(shown).collect()
}

fn shown(NotRead { cause, places, calls }: &NotRead) -> String {
    let (file, line) = places.first().unwrap();
    let more = if places.len() > 1 { format!(" and {} more", places.len() - 1) } else { String::new() };
    let calls = match calls.values().map(BTreeSet::len).sum() {
        0 => String::new(),
        1 => ", 1 call on its result".into(),
        count => format!(", {count} calls on its result"),
    };

    format!("{cause}: {file}:{line}{more}{calls}")
}

#[test]
fn a_body_that_a_package_calls_is_in_the_list() {
    let flow = format!("{HEAD}#[WorkflowMethod] function run() {{\nnew \\Own\\Order; }} }}");
    let library = "<?php namespace Own; class Order { function __construct() { $this->fill(); } private function fill(): int { return 1; } }";

    assert_eq!(each(&report(&with_package("not-read-package", &flow, library))), ["the body of Own\\Order::fill in the package own/own: src/Flow.php:3"]);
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
fn a_call_of_a_stub_with_a_class_that_is_absent_is_in_the_list() {
    let members = "#[WorkflowMethod] function run() {\nyield Workflow::newActivityStub('Absent')->send(); } }";

    assert_eq!(not_read("absent-stub", members), ["the method send of a stub that is not known: src/Flow.php:3"]);
}

#[test]
fn a_callback_that_is_not_known_is_in_the_list() {
    let members = "#[WorkflowMethod] function run(string $own, array $list) {\narray_map($own, $list);\nusort($list, $own); } }";

    assert_eq!(not_read("callback", members), ["a callable value that is not known: src/Flow.php:3 and 1 more"]);
}

#[test]
fn a_list_of_callbacks_that_is_not_known_is_in_the_list() {
    let members = "#[WorkflowMethod] function run(array $own) {\npreg_replace_callback_array($own, 'a'); } }";

    assert_eq!(not_read("callbacks", members), ["a callable value that is not known: src/Flow.php:3"]);
}

#[test]
fn a_method_of_the_sdk_that_a_function_of_php_calls_is_not_in_the_list() {
    let members = "#[WorkflowMethod] function run() {\nyield Promise::all(array_map([Workflow::class, 'timer'], [1, 2])); } }";

    assert_eq!(not_read("sdk-callback", members), [""; 0]);
}

#[test]
fn a_callback_that_is_known_or_absent_is_not_in_the_list() {
    let members = "#[WorkflowMethod] function run(array $list) {\narray_map(null, $list, $list);\narray_map('trim', $list);\narray_filter($list); } }";

    assert_eq!(not_read("known-callback", members), [""; 0]);
}
