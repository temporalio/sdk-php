use crate::support::everystate::Graph;
use crate::support::{options, project, replay};
use serde_json::{Value, json};
use std::panic::catch_unwind;
use twa::{Model, Project};

pub fn check(name: &str, settings: Value, distinct: usize, paths: usize, assumptions: &[&str]) {
    check_class(&format!("App\\Constructs\\{name}Workflow"), settings, distinct, paths, assumptions);
}

pub fn check_class(class: &str, settings: Value, distinct: usize, paths: usize, assumptions: &[&str]) {
    let options = options(settings);
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options).unwrap();
    let specification = crate::support::everystate::Specification::new(&model);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");

    let graph = specification.graph();
    let selected = Graph::paths(&graph);
    replay(&selected, class, &options.arguments);

    assert_eq!(
        (&report["distinct"], selected.len(), &model.assumptions[..]),
        (&json!(distinct), paths, &assumptions.iter().map(ToString::to_string).collect::<Vec<_>>()[..])
    );
}

pub fn unknown(value: &str, place: &str) -> String {
    format!("The tool does not know {value} in {place}. It takes the result as a value that the model does not know.")
}

fn unknown_array(function: &str, place: &str) -> String {
    format!(
        "The tool does not know the value that {function}() gives in {place}. It takes the result as a value that the model does not know and assumes that the call raises no PHP error."
    )
}

fn first_execution(place: &str) -> String {
    format!("The model takes Workflow::isReplaying() in {place} as false. The check does not see a replay. A branch on this value can break a replay.")
}

fn accepts_id(field: &str, id: &str) -> bool {
    let class = "App\\Constructs\\KnownIdsWorkflow";
    let options = options(json!({ "results": { "Hello.compose": ["Hi"], "Child": ["ok"] } }));
    let model = Model::convert(&Project::open(&project()).unwrap(), class, &options).unwrap();
    let mut graph = crate::support::everystate::Specification::new(&model).graph();
    for frame in graph.states.values_mut().flat_map(|state| &mut state.commands) {
        for command in frame.as_array_mut().unwrap() {
            if let Some(known) = command.get_mut(field) {
                *known = json!(id);
            }
        }
    }

    catch_unwind(|| replay(&graph.paths(), class, &options.arguments)).is_ok()
}

#[test]
fn remainder() {
    check("Modulo", json!({ "arguments": [-7, 3] }), 2, 1, &[]);
}

#[test]
fn bit_operators() {
    check("Bitwise", json!({ "arguments": [-6, 11] }), 2, 1, &[]);
}

#[test]
fn distinct_values() {
    check("Distinct", json!({ "arguments": [["a", "b", "a"], [3, 1, 3, 1]] }), 2, 1, &[]);
}

#[test]
fn bit_shifts() {
    check("Shift", json!({ "arguments": [-9, 3] }), 2, 1, &[]);
}

#[test]
fn power() {
    check("Power", json!({ "arguments": [-3, 5] }), 2, 1, &[]);
}

#[test]
fn spaceship() {
    check("Spaceship", json!({ "arguments": [3, null] }), 2, 1, &[]);
}

#[test]
fn exclusive_or() {
    check("ExclusiveOr", json!({ "arguments": [true, 5] }), 2, 1, &[]);
}

#[test]
fn division() {
    let assumptions = [
        unknown("the quotient", "DivisionWorkflow.php:17"),
        unknown("the quotient", "DivisionWorkflow.php:20"),
        unknown("the quotient", "DivisionWorkflow.php:25"),
    ];

    check("Division", json!({ "arguments": [7, 2] }), 2, 1, &assumptions.each_ref().map(String::as_str));
}

#[test]
fn float_numbers() {
    let numbers = [
        unknown("the float 1.5", "FloatNumberWorkflow.php:16"),
        unknown("the float of the conversion", "FloatNumberWorkflow.php:18"),
        unknown("the float 0.25", "FloatNumberWorkflow.php:18"),
    ];

    check("FloatNumber", json!({ "arguments": [4] }), 2, 1, &numbers.each_ref().map(String::as_str));
}

#[test]
fn unary_plus_and_silence() {
    check("UnaryPlus", json!({ "arguments": [4] }), 2, 1, &[]);
}

#[test]
fn static_properties_that_the_run_changes() {
    let property = |name: &str, change: u32, line: u32| {
        unknown(&format!("the value of the static property ${name} (StaticStateWorkflow.php:{change} changes it)"), &format!("StaticStateWorkflow.php:{line}"))
    };
    let properties = [("runs", 22, 22), ("runs", 22, 23), ("runs", 22, 24), ("runs", 22, 29), ("log", 25, 29), ("last", 27, 29)]
        .map(|(name, change, line)| property(name, change, line));

    check("StaticState", json!({ "arguments": ["Ann"] }), 2, 1, &properties.each_ref().map(String::as_str));
}

#[test]
fn increment_of_an_unknown_number() {
    check("UnknownIncrement", json!({}), 2, 1, &[]);
}

#[test]
fn context_of_the_workflow() {
    let values = [
        unknown("the header of the workflow", "ContextWorkflow.php:19"),
        unknown("the object of the input", "ContextWorkflow.php:23"),
        unknown("the result of Workflow::getLastCompletionResult()", "ContextWorkflow.php:23"),
    ];

    check("Context", json!({ "arguments": ["Ann"] }), 4, 1, &values.each_ref().map(String::as_str));
}

#[test]
fn activity_stub_of_two_classes() {
    check("Polymorphic", json!({ "arguments": ["Ann", false] }), 5, 1, &[]);
}

#[test]
fn activity_stub_that_an_array_gets() {
    check("PushedStub", json!({ "arguments": ["Ann"] }), 3, 1, &[]);
}

#[test]
fn unknown_arguments_of_php_functions() {
    let accepted = [("abs", 20), ("max", 21), ("min", 22), ("array_key_exists", 24), ("intdiv", 25)].map(|(name, line)| {
        format!(
            "The tool does not know the value of the argument of {name}() in UnknownArgumentsWorkflow.php:{line}. It assumes that {name}() accepts the value."
        )
    });

    check("UnknownArguments", json!({}), 2, 1, &accepted.each_ref().map(String::as_str));
}

#[test]
fn sum_of_an_array_that_has_other_values_than_integers() {
    let values =
        [unknown("the sum of values that can be other than integers", "SumOfUnknownWorkflow.php:16"), unknown("the float 1.5", "SumOfUnknownWorkflow.php:16")];

    check("SumOfUnknown", json!({ "arguments": [3] }), 2, 1, &values.each_ref().map(String::as_str));
}

#[test]
fn child_workflow_that_start_starts() {
    check("StartedChild", json!({ "arguments": ["Ann"], "results": { "Child": ["ok"] } }), 36, 30, &[]);
}

#[test]
fn child_result_before_the_start() {
    check("ChildResultBeforeStart", json!({ "results": { "Child": ["ok"] } }), 2, 1, &[]);
}

#[test]
fn signal_of_a_typed_child_before_the_start() {
    check("ChildSignalBeforeStart", json!({}), 2, 1, &[]);
}

#[test]
fn replay_flag_as_a_value() {
    check("Replaying", json!({}), 3, 1, &[17, 23].map(|line| first_execution(&format!("ReplayingWorkflow.php:{line}"))).each_ref().map(String::as_str));
}

#[test]
fn replay_flag_that_selects_a_branch() {
    check("ReplayFlag", json!({}), 3, 1, &[17, 21, 25].map(|line| first_execution(&format!("ReplayFlagWorkflow.php:{line}"))).each_ref().map(String::as_str));
}

#[test]
fn known_ids() {
    check("KnownIds", json!({ "results": { "Hello.compose": ["Hi"], "Child": ["ok"] } }), 6, 2, &[]);
}

#[test]
fn another_activity_id_is_rejected() {
    assert!(!accepts_id("activityId", "other"));
}

#[test]
fn another_workflow_id_is_rejected() {
    assert!(!accepts_id("workflowId", "other"));
}

#[test]
fn text_of_a_float_to_an_integer() {
    check("FloatText", json!({ "arguments": ["-2.75"] }), 3, 1, &[]);
}

#[test]
fn text_of_a_long_number_to_an_integer() {
    let value = "the integer of the conversion";

    check("LongNumber", json!({ "arguments": ["1234567890123"] }), 3, 1, &[&unknown(value, "LongNumberWorkflow.php:19")]);
}

#[test]
fn random_values() {
    let accepted = |name| format!("The tool does not know the function {name}() in RandomWorkflow.php:19. It assumes that the call raises no PHP error.");
    let values = [accepted("mt_rand"), accepted("rand"), unknown("the result of uniqid()", "RandomWorkflow.php:19")];

    check("Random", json!({}), 3, 1, &values.each_ref().map(String::as_str));
}

#[test]
fn child_workflow_id_that_is_not_constant() {
    let assumption = unknown("the child workflow ID", "ChildIdWorkflow.php:21");

    check("ChildId", json!({ "arguments": ["Ann"], "results": { "Child": ["ok"] } }), 5, 2, &[&assumption]);
}

#[test]
fn activity_id_that_is_not_constant() {
    let assumption = unknown("the activity ID", "ActivityIdWorkflow.php:20");

    check("ActivityId", json!({ "arguments": ["Ann"] }), 3, 1, &[&assumption]);
}

#[test]
fn trace_with_an_explicit_child_workflow_id_replays() {
    let settings =
        json!({ "arguments": ["Ann"], "results": { "Child": ["ok"] }, "rules": { "NeverEnds": { "never": { "status": "completed" } } }, "engine": "model" });
    let class = "App\\Constructs\\ChildIdWorkflow";
    let outcomes = crate::engines::checked(class, &settings, "model").unwrap();
    let trace = serde_json::to_value(&outcomes[0]).unwrap();
    let (text, is_equal) = twa::replay(&Project::open(&project()).unwrap(), class, &options(settings), &trace, None).unwrap();

    assert!(is_equal, "{text}");
}

#[test]
fn external_workflow_stubs() {
    let exists = |line| format!("The tool assumes that the external workflow in ExternalWorkflow.php:{line} exists and is open.");
    let assumptions = [21, 22, 24].map(exists);

    check("External", json!({ "arguments": ["order"] }), 7, 2, &assumptions.each_ref().map(String::as_str));
}

#[test]
fn cancel_of_the_signal_to_an_external_workflow() {
    let assumption = "The tool assumes that the external workflow in CancelledExternalWorkflow.php:18 exists and is open.";

    check("CancelledExternal", json!({ "cancellable": true }), 5, 2, &[assumption]);
}

#[test]
fn result_of_a_child_signal() {
    check("ChildSignalResult", json!({ "results": { "Child": ["ok"] } }), 7, 3, &[]);
}

#[test]
fn promises_and_scopes_in_one_combinator() {
    check("MixedRace", json!({ "results": { "a": ["step"] } }), 9, 3, &[]);
}

#[test]
fn class_name_of_a_failure() {
    check("ClassOfFailure", json!({ "results": { "Child": ["ok"] }, "failures": { "Child": ["down"] } }), 11, 8, &[]);
}

#[test]
fn constructor_that_does_not_get_the_workflow_arguments() {
    check("PlainConstructor", json!({ "arguments": [{ "name": "Ann" }] }), 3, 1, &[]);
}

#[test]
fn text_of_an_object_that_holds_an_object() {
    check("NestedText", json!({ "arguments": ["Ann"] }), 3, 1, &[&unknown("the text of the App\\Constructs\\Path object", "NestedTextWorkflow.php:20")]);
}

#[test]
fn null_that_fails_the_type_of_a_parameter() {
    check("NullArgument", json!({ "arguments": [null] }), 2, 1, &[]);
}

#[test]
fn nullable_argument_that_is_not_null() {
    check("NullArgument", json!({ "arguments": ["Ann"] }), 3, 1, &[]);
}

#[test]
fn promise_callbacks_that_change_the_workflow() {
    check("Callback", json!({ "results": { "a": [2] }, "failures": { "a": ["broken"] } }), 10, 6, &[]);
}

#[test]
fn promise_callbacks_that_send_commands() {
    check("CommandInCallback", json!({ "results": { "a": [2], "b": [3], "c": [4] } }), 10, 3, &[]);
}

#[test]
fn promise_callback_runs_in_the_scope_of_the_promise() {
    check("ForeignCallback", json!({ "results": { "a": [2], "b": [3] } }), 28, 14, &[]);
}

#[test]
fn callback_of_a_settled_timer_runs_in_the_scope_of_the_timer() {
    check("TimerCallback", json!({ "results": { "b": [3] } }), 12, 5, &[]);
}

#[test]
fn mutex_and_promise_as_conditions() {
    let settings = json!({ "results": { "a": [2] }, "failures": { "a": ["broken"] }, "signals": { "ready": [[]], "release": [[]] } });
    check("MixedConditions", settings, 22, 11, &[]);
}

#[test]
fn instanceof_with_a_class_name_in_a_parameter() {
    check("NamedInstanceOf", json!({ "results": { "Hello.compose": ["Hi"] }, "failures": { "Hello.compose": ["down"] } }), 11, 9, &[]);
}

#[test]
fn mixed_values_in_a_condition() {
    check("MixedCondition", json!({ "arguments": [[0, "0", "", "a", [], [0], null, false, true, -1, { "a": 1 }]] }), 3, 1, &[]);
}

#[test]
fn text_of_a_bool() {
    check("BoolText", json!({ "arguments": [true] }), 3, 1, &[]);
}

#[test]
fn activity_that_the_sdk_rejects() {
    check("RejectedActivity", json!({}), 2, 1, &[]);
}

#[test]
fn activity_class_without_a_source() {
    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Constructs\\AbsentActivityWorkflow", &options(json!({}))).err();

    assert_eq!(
        error.map(|error| error.to_string()).as_deref(),
        Some(
            "Unsupported activity stub of the class App\\Constructs\\AbsentActivities, which has no source in the project in AbsentActivityWorkflow.php:20. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json."
        )
    );
}

#[test]
fn activity_that_the_interface_does_not_have_fails_the_workflow() {
    check("UndefinedActivity", json!({}), 2, 1, &[]);
}

#[test]
fn goto_a_label_before_it() {
    check("BackwardGoto", json!({ "arguments": [4] }), 5, 1, &[]);
}

#[test]
fn goto_a_label_after_it() {
    check("ForwardGoto", json!({ "arguments": [2] }), 4, 1, &[]);
}

#[test]
fn goto_a_label_inside_another_statement() {
    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Constructs\\UnstructuredGotoWorkflow", &options(json!({}))).err();

    assert_eq!(
        error.map(|error| error.to_string()).as_deref(),
        Some(
            "Unsupported goto to a label that is not in a statement list around it in UnstructuredGotoWorkflow.php:17. To check this code, give the option \"engine\": \"run\"."
        )
    );
}

#[test]
fn echo_and_print() {
    check("Printed", json!({ "arguments": ["Ann"] }), 3, 1, &[]);
}

#[test]
fn static_variable() {
    check(
        "StaticVariable",
        json!({}),
        3,
        1,
        &[
            "The tool does not know the static value in StaticVariableWorkflow.php:19. It assumes that the value is a number.",
            &unknown("the value of the static variable $count", "StaticVariableWorkflow.php:19"),
            &unknown("the value of the static variable $count", "StaticVariableWorkflow.php:20"),
            "The tool does not know the static value in StaticVariableWorkflow.php:20. It assumes that the value is an array.",
            &unknown("the value of the static variable $count", "StaticVariableWorkflow.php:24"),
            &unknown("the value of the static variable $count", "StaticVariableWorkflow.php:28"),
        ],
    );
}

#[test]
fn yield_with_a_key() {
    check("YieldKey", json!({}), 3, 1, &[]);
}

#[test]
fn short_ternary() {
    check("ShortTernary", json!({ "arguments": [null, { "size": 0 }] }), 3, 1, &[]);
}

#[test]
fn nullsafe_call_on_the_result_of_a_call() {
    check("NullsafeCall", json!({ "arguments": [false] }), 3, 1, &[]);
}

#[test]
fn heredoc_with_values() {
    check("Heredoc", json!({ "arguments": ["Ann"] }), 3, 1, &[]);
}

#[test]
fn sprintf_with_widths_and_positions() {
    check("Sprintf", json!({ "arguments": [42, "Ann", null] }), 3, 1, &[]);
}

#[test]
fn sprintf_with_a_text_that_the_model_does_not_know() {
    check(
        "SprintfUnknown",
        json!({ "arguments": [42, "%d"] }),
        3,
        1,
        &["The tool does not know the text of sprintf() in SprintfUnknownWorkflow.php:19. It assumes that the arguments fit the format."],
    );
}

#[test]
fn array_functions_with_a_callback() {
    check("Mapped", json!({ "arguments": [[4, 5]] }), 6, 2, &[]);
}

#[test]
fn array_functions_that_change_a_variable() {
    check("Sorted", json!({ "arguments": [[3, 1, 2]] }), 3, 1, &[&unknown_array("usort", "SortedWorkflow.php:24")]);
}

#[test]
fn array_chunk_with_a_wrong_length() {
    check("ChunkError", json!({ "arguments": [0] }), 3, 1, &[]);
}

#[test]
fn arrays_with_an_order_that_the_model_does_not_know() {
    check(
        "SortedTexts",
        json!({}),
        3,
        1,
        &[
            &unknown_array("sort", "SortedTextsWorkflow.php:19"),
            &unknown_array("preg_match", "SortedTextsWorkflow.php:22"),
            "The tool does not know the function preg_match() in SortedTextsWorkflow.php:22. It assumes that the call raises no PHP error.",
            &unknown("the float M_PI", "SortedTextsWorkflow.php:24"),
        ],
    );
}

#[test]
fn enum_from_a_known_value() {
    check("EnumLookup", json!({ "arguments": ["h"] }), 3, 1, &[]);
}

#[test]
fn enum_from_a_value_without_a_case() {
    check("EnumLookup", json!({ "arguments": ["x"] }), 3, 1, &[]);
}

#[test]
fn clone_of_an_object() {
    check("Cloned", json!({}), 3, 1, &[]);
}

#[test]
fn conversion_to_an_integer() {
    check("Integers", json!({ "arguments": ["042 apples", null] }), 3, 1, &[]);
}

#[test]
fn closure_as_a_constructor_argument() {
    check("ClosureArgument", json!({ "arguments": [3] }), 3, 1, &[]);
}

#[test]
fn closure_from_a_callable() {
    check("FromCallable", json!({}), 3, 1, &[]);
}

#[test]
fn array_functions_with_an_array_that_the_model_does_not_know() {
    check(
        "UnknownArrays",
        json!({ "arguments": ["[{\"name\":\"Ann\",\"age\":3}]"] }),
        3,
        1,
        &[
            "The tool does not know the function json_decode() in UnknownArraysWorkflow.php:18. It assumes that the call raises no PHP error.",
            &unknown_array("array_map", "UnknownArraysWorkflow.php:19"),
            &unknown_array("usort", "UnknownArraysWorkflow.php:20"),
            &unknown_array("reset", "UnknownArraysWorkflow.php:22"),
        ],
    );
}

#[test]
fn object_from_an_array() {
    check("ObjectConversion", json!({ "arguments": ["Ann"] }), 3, 1, &[&unknown("the object of the conversion", "ObjectConversionWorkflow.php:17")]);
}

#[test]
fn property_that_the_constructor_creates() {
    check("DynamicProperty", json!({}), 3, 1, &[]);
}

#[test]
fn trait_with_adaptations() {
    check("TraitAdaptation", json!({}), 3, 1, &[]);
}

#[test]
fn argument_that_fails_the_parameter_type() {
    check("ParameterType", json!({ "arguments": [false] }), 2, 1, &[]);
}

#[test]
fn absent_key_as_a_typed_argument() {
    check("AbsentKeyArgument", json!({}), 2, 1, &[]);
}

#[test]
fn child_that_a_builder_abandons() {
    check("AbandonedChild", json!({}), 2, 1, &[]);
}

#[test]
fn yield_of_a_time() {
    check("YieldedTime", json!({}), 3, 1, &[]);
}

#[test]
fn repeated_method_starts_without_its_old_variables() {
    check("RepeatedMethod", json!({}), 3, 1, &[]);
}

#[test]
fn repeated_generator_starts_without_its_old_variables() {
    check("RepeatedGenerator", json!({}), 4, 1, &[]);
}

#[test]
fn repeated_closure_starts_without_its_old_variables() {
    check("RepeatedClosure", json!({}), 3, 1, &[]);
}

#[test]
fn reference_of_each_call_of_a_method() {
    check("RepeatedReference", json!({}), 4, 1, &[]);
}

#[test]
fn reference_of_a_closure_that_another_method_calls() {
    check("SharedReference", json!({ "arguments": [100] }), 3, 1, &[]);
}

#[test]
fn reference_of_a_closure_in_a_closure() {
    check("NestedReference", json!({}), 4, 1, &[]);
}

#[test]
fn reference_in_an_update_validator() {
    check("ReferenceValidator", json!({ "updates": { "add": [[[1, 2]], [[0]]] }, "maxMessages": 2 }), 6, 3, &[]);
}

#[test]
fn reference_parameter() {
    check("ReferenceParameter", json!({ "arguments": [5] }), 4, 1, &[]);
}

#[test]
fn foreach_by_reference() {
    check("ForeachReference", json!({ "arguments": [4] }), 4, 1, &[]);
}

#[test]
fn reference_parameter_in_a_condition() {
    check("ReferenceCondition", json!({}), 3, 1, &[]);
}

#[test]
fn reference_parameter_of_a_captured_variable() {
    check("ReferenceCapture", json!({}), 3, 1, &[]);
}

#[test]
fn reference_parameter_in_an_operand() {
    check("ReferenceOperand", json!({}), 3, 1, &[]);
}

#[test]
fn foreach_by_reference_in_a_repeated_method() {
    check("ForeachReferenceNested", json!({}), 3, 1, &[]);
}

#[test]
fn reference_of_a_variable_in_a_loop() {
    check("ReferenceLoop", json!({ "arguments": [5] }), 12, 1, &[]);
}

#[test]
fn closure_with_a_reference_in_a_loop_gets_an_element() {
    check("LoopCaptureReference", json!({}), 3, 1, &[]);
}

#[test]
fn closure_with_a_value_in_a_loop_gets_an_element() {
    check("LoopCaptureValue", json!({}), 3, 1, &[]);
}

#[test]
fn closure_in_a_loop_gets_an_element_and_a_call() {
    check("LoopArguments", json!({}), 3, 1, &[]);
}

#[test]
fn method_in_a_loop_gets_an_element_and_a_call() {
    check("LoopMethodArguments", json!({}), 3, 1, &[]);
}

#[test]
fn closure_in_a_loop_calls_a_closure() {
    check("LoopNestedClosure", json!({}), 3, 1, &[]);
}

#[test]
fn one_of_two_closures_in_a_loop_gets_an_element() {
    check("LoopClosureChoice", json!({}), 3, 1, &[]);
}

#[test]
fn value_before_its_change_in_a_write_to_a_property() {
    check("OldValue", json!({}), 3, 1, &[]);
}

#[test]
fn guarded_value_before_a_check_of_the_target() {
    check("GuardedValue", json!({}), 3, 1, &[]);
}

#[test]
fn old_key_and_old_index_before_a_step() {
    check("OldIndex", json!({}), 3, 1, &[]);
}

#[test]
fn anonymous_class_that_extends_an_error() {
    check("AnonymousError", json!({}), 3, 1, &[]);
}

#[test]
fn anonymous_class_with_arguments_and_methods() {
    check("AnonymousClass", json!({ "arguments": ["Ann"] }), 3, 1, &[]);
}

#[test]
fn exceptions_that_give_their_own_message() {
    check("FixedMessages", json!({}), 3, 1, &[]);
}

#[test]
fn exception_that_changes_its_message() {
    check("RewordedMessage", json!({}), 3, 1, &[]);
}

#[test]
fn comparisons_that_the_model_does_not_calculate() {
    let operators = [("<", 20), ("<=>", 21), ("==", 22), ("==", 23), ("==", 24), ("==", 25)];
    let results =
        operators.map(|(operator, line)| unknown(&format!("the result of the operator {operator}"), &format!("UnknownComparisonWorkflow.php:{line}")));
    let maximum = unknown("the value that max() gives", "UnknownComparisonWorkflow.php:26");
    let assumptions: Vec<&str> = results.iter().chain([&maximum]).map(String::as_str).collect();

    check("UnknownComparison", json!({ "arguments": ["a", 3] }), 3, 1, &assumptions);
}

#[test]
fn numeric_text_in_arithmetic() {
    let place = |line| format!("NumericTextWorkflow.php:{line}");
    let result = |operator, line| unknown(&format!("the result of the operator {operator}"), &place(line));
    let number = |line| format!("The tool does not know the text in {}. It assumes that the text is a number.", place(line));
    let assumptions = [
        unknown("the value of the increment", &place(19)),
        number(21),
        result("+", 21),
        number(24),
        result("*", 24),
        result("-", 24),
        format!("The tool does not know the right side of the operator % in {}. It assumes that the value is not zero.", place(24)),
        result("%", 24),
        result("+", 24),
    ];

    check("NumericText", json!({ "arguments": ["5", null] }), 3, 1, &assumptions.each_ref().map(String::as_str));
}

#[test]
fn sort_with_a_callback_that_gives_a_bool() {
    check("SortedByBool", json!({ "arguments": [[13, 21, 3, 42, 11]] }), 3, 1, &[&unknown_array("usort", "SortedByBoolWorkflow.php:18")]);
}

#[test]
fn right_side_that_the_model_does_not_know() {
    check(
        "UnknownDivisor",
        json!({ "arguments": ["2"] }),
        3,
        1,
        &[
            "The tool does not know the function json_decode() in UnknownDivisorWorkflow.php:19. It assumes that the call raises no PHP error.",
            "The tool does not know the right side of the operator << in UnknownDivisorWorkflow.php:19. It assumes that the value is not negative.",
            "The tool does not know the operands of the operator << in UnknownDivisorWorkflow.php:19. It assumes that the operation raises no PHP error.",
        ],
    );
}

#[test]
fn names_of_a_variable() {
    let assumptions = [
        "The tool does not know the items of the argument unpacking in DynamicNamesWorkflow.php:25. It assumes that the items fit the parameters.",
        "The tool does not know the operands of the operator * in DynamicNamesWorkflow.php:53. It assumes that the operation raises no PHP error.",
        "The tool does not know the function explode() in DynamicNamesWorkflow.php:33. It assumes that the call raises no PHP error.",
    ];

    check("DynamicNames", json!({ "arguments": [3] }), 4, 1, &assumptions);
}

#[test]
fn names_of_a_foreach_variable() {
    check("ListedNames", json!({}), 6, 1, &[]);
}

#[test]
fn names_as_callbacks() {
    check("NamedCallbacks", json!({}), 5, 1, &[]);
}

#[test]
fn yield_from_an_array() {
    check("YieldedArray", json!({}), 6, 1, &[]);
}

#[test]
fn clone_with_a_clone_method() {
    check("CopiedObject", json!({}), 3, 1, &[]);
}

#[test]
fn unpacked_array() {
    let mapped = unknown_array("array_map", "UnpackedItemsWorkflow.php:22");
    let assumptions = [
        "The tool does not know the function explode() in UnpackedItemsWorkflow.php:20. It assumes that the call raises no PHP error.",
        "The tool does not know the items of the argument unpacking in UnpackedItemsWorkflow.php:22. It assumes that the items fit the parameters.",
        "The tool does not know the value of the result of App\\Constructs\\UnpackedItemsWorkflow::first() in UnpackedItemsWorkflow.php:37. It assumes that the value fits the type int.",
        &mapped,
    ];

    check("UnpackedItems", json!({ "arguments": ["a,b"] }), 3, 1, &assumptions);
}

#[test]
fn handlers_that_the_workflow_registers() {
    let settings = json!({ "arguments": [], "signals": { "pick": [[1]], "add": [[2]] }, "updates": { "set": [[2], [6]] }, "maxMessages": 2 });

    check("RegisteredHandlers", settings, 23, 14, &[]);
}

#[test]
fn instance_of_the_workflow() {
    check("Instance", json!({}), 3, 1, &[]);
}

#[test]
fn command_in_a_clone_method() {
    check("CommandInClone", json!({}), 2, 1, &[]);
}

#[test]
fn yield_from_a_method_that_gives_an_array() {
    check("ArrayDelegation", json!({}), 2, 1, &[]);
}

#[test]
fn unpacked_values_of_a_format() {
    check("FormattedText", json!({ "arguments": [3] }), 3, 1, &[]);
}

#[test]
fn static_property_that_a_class_outside_the_project_directory_changes() {
    let root = std::path::absolute("target/outside-static").unwrap();
    let project = root.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(root.join("shared")).unwrap();
    std::fs::write(project.join("composer.json"), r#"{"autoload":{"psr-4":{"App\\Constructs\\":"../shared/"}}}"#).unwrap();
    std::fs::copy("tests/php/workflows/Constructs/StaticCounterWorkflow.php", root.join("shared/StaticCounterWorkflow.php")).unwrap();

    let model = Model::convert(&Project::open(&project).unwrap(), "App\\Constructs\\StaticCounterWorkflow", &options(json!({}))).unwrap();

    let unknown = |line| {
        format!(
            "The tool does not know the value of the static property $count (StaticCounterWorkflow.php:20 changes it) in StaticCounterWorkflow.php:{line}. It takes the result as a value that the model does not know."
        )
    };
    assert_eq!(model.assumptions, [unknown(18), unknown(20)]);
}

#[test]
fn splice_of_a_known_array() {
    check("KnownBatch", json!({}), 5, 1, &[]);
}

#[test]
fn sort_by_the_keys() {
    check("SortedKeys", json!({}), 5, 1, &[&unknown("the float 0.5", "SortedKeysWorkflow.php:21")]);
}

#[test]
fn sort_by_keys_with_an_order_that_the_model_does_not_know() {
    check(
        "SortedMixedKeys",
        json!({}),
        3,
        1,
        &[19, 21, 23].map(|line| unknown_array("ksort", &format!("SortedMixedKeysWorkflow.php:{line}"))).each_ref().map(String::as_str),
    );
}

#[test]
fn hooks_of_a_parent_class() {
    check("InheritedPropertyHooks", json!({}), 3, 1, &[]);
}

#[test]
fn property_with_a_get_hook() {
    check("PropertyHooks", json!({ "signals": { "pay": [[3], [6]] } }), 4, 2, &[]);
}

#[test]
fn first_and_last_key_of_an_array() {
    check("ArrayKey", json!({ "arguments": [1] }), 3, 1, &[]);
}

#[test]
fn unknown_value_beside_each_kind_of_list() {
    let reversed = "The tool does not know the function strrev() in UnknownBesideWorkflow.php:28. It assumes that the call raises no PHP error.";

    for form in ["keys", "nested", "order", "enum", "object", "appended"] {
        check("UnknownBeside", json!({ "arguments": [form] }), 3, 1, &[reversed]);
    }
}
