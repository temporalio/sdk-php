use crate::constructs::{check, unknown};
use crate::rules::outcomes;
use crate::support::{assumed, not_run, options, project};
use serde_json::{Value, json};
use twa::{Model, Project, Verdict};

fn refusal(name: &str, settings: Value) -> Option<String> {
    Model::convert(&Project::open(&project()).unwrap(), &format!("App\\Constructs\\{name}"), &options(settings)).err().map(|error| error.to_string())
}

fn verdict(name: &str, mut settings: Value, check: &str) -> Option<Verdict> {
    settings["standard"] = json!(true);

    outcomes(&format!("App\\Constructs\\{name}"), settings).into_iter().find(|outcome| outcome.check == check).map(|outcome| outcome.verdict)
}

fn payload(place: &str) -> String {
    unknown("the payload of a promise, a scope or a stub", place)
}

#[test]
fn promise_as_an_argument_of_an_activity() {
    let settings = json!({ "arguments": [{ "title": "a" }], "results": { "analyze": ["done"] } });

    check("UnyieldedResult", settings, 2, 1, &[&payload("UnyieldedResultWorkflow.php:26")]);
}

#[test]
fn run_that_waits_for_no_activity_ends_with_open_operations() {
    let settings = json!({ "arguments": [{ "title": "a" }] });

    assert_eq!(verdict("UnyieldedResultWorkflow", settings, "StandardNoOpenOperationAtTheEnd"), Some(Verdict::Violated));
}

#[test]
fn promises_and_scopes_in_an_argument() {
    check("PromiseArguments", json!({ "arguments": [false] }), 7, 3, &[&payload("PromiseArgumentsWorkflow.php:23")]);
}

#[test]
fn original_message_of_a_previous_error_in_a_variable() {
    let values = [("getOriginalMessage", 24), ("getType", 25)]
        .map(|(name, line)| unknown(&format!("the result of {name}()"), &format!("UnknownOriginalMessageWorkflow.php:{line}")));

    check("UnknownOriginalMessage", json!({ "failures": { "a": ["broken"] } }), 7, 5, &values.each_ref().map(String::as_str));
}

#[test]
fn float_inputs() {
    let settings = json!({ "arguments": [{ "angle": 1.0, "speed": 1.5, "width": 4, "x": 0 }, 2.5], "signals": { "move": [[{ "angle": 0.5, "speed": null, "width": 4, "x": 0 }, 1.5]] } });

    let place = |line: u32| format!("FloatInputWorkflow.php:{line}");
    let property = |name: &str, line: u32| unknown(&format!("the float in the property App\\Constructs\\Position::${name}"), &place(line));
    let assumptions = [
        property("angle", 19),
        property("speed", 19),
        unknown("the default value of the property App\\Constructs\\Position::$length", "Position.php:11"),
        unknown("the float in the argument $factor", &place(19)),
        property("angle", 29),
        unknown("the float in the argument $factor", &place(29)),
        not_run("sin()", &place(32)),
        not_run("cos()", &place(33)),
    ];

    check("FloatInput", settings, 5, 2, &assumptions.each_ref().map(String::as_str));
}

#[test]
fn text_parameter_does_not_accept_a_float() {
    assert_eq!(
        refusal("NullArgumentWorkflow", json!({ "arguments": [1.5] })).as_deref(),
        Some("The type string does not accept the type float in NullArgumentWorkflow.php:15.")
    );
}

#[test]
fn loose_search_in_a_list() {
    check("LooseList", json!({ "arguments": [["Ann", "Bob"], [1, 2], "Bob", 2] }), 2, 1, &[]);
}

#[test]
fn loose_search_in_a_list_that_changes() {
    check("ChangedList", json!({ "results": { "calculate": [["a", "a", null, "b"]] } }), 7, 2, &[]);
}

#[test]
fn run_that_waits_for_an_empty_list_ends_with_open_operations() {
    let settings = json!({ "results": { "calculate": [["a"]] } });

    assert_eq!(verdict("ChangedListWorkflow", settings, "StandardNoOpenOperationAtTheEnd"), Some(Verdict::Violated));
}

#[test]
fn loop_over_an_unknown_value() {
    assert_eq!(
        refusal("UnknownIterationWorkflow", json!({})).as_deref(),
        Some("Unsupported call on a value that the model does not know in UnknownIterationWorkflow.php:19.")
    );
}

#[test]
fn new_object_as_the_default_of_an_argument() {
    check("NewDefault", json!({}), 3, 1, &[]);
}

#[test]
fn decrement_of_null_gives_null() {
    check("Decrement", json!({ "arguments": [null, 5] }), 2, 1, &[]);
}

#[test]
fn increment_of_an_element_with_a_computed_key() {
    check("CountedVotes", json!({ "arguments": ["down"] }), 3, 1, &[]);
}

#[test]
fn option_from_an_object_that_a_call_creates() {
    check(
        "CreatedChildId",
        json!({ "arguments": ["Ann"], "results": { "Child": ["ok"] } }),
        5,
        2,
        &[&unknown("the child workflow ID", "CreatedChildIdWorkflow.php:27")],
    );
}

#[test]
fn built_in_class_without_a_source() {
    let calls = [
        ("new ReflectionClass()", 16),
        ("new ArrayObject()", 17),
        ("ReflectionClass::getShortName()", 19),
        ("ArrayObject::count()", 19),
        ("new ArrayObject()", 19),
        ("IntlChar::chr()", 19),
    ]
    .map(|(call, line)| not_run(call, &format!("BuiltInClassWorkflow.php:{line}")));

    check("BuiltInClass", json!({ "arguments": ["Ann"] }), 2, 1, &calls.each_ref().map(String::as_str));
}

#[test]
fn built_in_class_with_the_workflow_as_an_argument() {
    let reason = |call: &str, class: &str, place: &str| {
        format!("Unsupported argument of {call}() that is not data: the class {class} is a class of PHP that the model does not contain in {place}.")
    };

    assert_eq!(refusal("ReflectedWorkflow", json!({})), Some(reason("new ReflectionClass", "ReflectionClass", "ReflectedWorkflow.php:16")));
    assert_eq!(
        refusal("ReflectedArgumentWorkflow", json!({})),
        Some(reason("ReflectionProperty->setValue", "ReflectionProperty", "ReflectedArgumentWorkflow.php:17"))
    );
}

#[test]
fn class_without_a_source_and_data_as_arguments() {
    let class = "App\\Constructs\\AbsentStaticCallWorkflow";
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options(json!({ "arguments": ["Ann"], "failures": { "a": ["broken"] } }))).unwrap();
    let report = crate::support::everystate::Specification::new(&model).check();

    assert_eq!(report["status"], "ok", "{report}");
    assert_eq!(
        assumed(&model.assumptions, &model.library_calls),
        [
            not_run("Log::error()", "AbsentStaticCallWorkflow.php:21"),
            not_run("new Price()", "AbsentStaticCallWorkflow.php:22"),
            not_run("Price::parse()", "AbsentStaticCallWorkflow.php:23"),
        ]
    );
}

#[test]
fn class_without_a_source_and_other_arguments() {
    for (name, call, class, line) in [
        ("AbsentClosureArgument", "Log::error", "Log", 16),
        ("AbsentWorkflowArgument", "Log::error", "Log", 16),
        ("AbsentPromiseArgument", "Log::error", "Log", 17),
        ("AbsentStubArgument", "Log::error", "Log", 17),
        ("AbsentObjectArgument", "new Envelope", "Envelope", 16),
    ] {
        assert_eq!(
            refusal(&format!("{name}Workflow"), json!({})),
            Some(format!(
                "Unsupported argument of {call}() that is not data: the class Vendor\\Absent\\{class} has no source in the project in {name}Workflow.php:{line}. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json."
            ))
        );
    }
}
