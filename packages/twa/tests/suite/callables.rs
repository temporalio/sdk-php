use crate::real::results_of_class;
use crate::support::{options, project};
use serde_json::{Value, json};
use twa::{Model, Project};

fn results(name: &str) -> Vec<String> {
    results_with(name, json!({}))
}

fn results_with(name: &str, settings: Value) -> Vec<String> {
    results_of_class(&format!("App\\Callables\\{name}Workflow"), settings)
}

fn items(name: &str) -> Vec<Value> {
    let [result] = &results(name)[..] else { panic!("{name} has more than one result") };
    let items: Vec<Value> = serde_json::from_str(result).unwrap();

    items.into_iter().map(|item| item["value"].clone()).collect()
}

fn check_refusal(name: &str, reason: &str) {
    let project = Project::open(&project()).unwrap();
    let error = Model::convert(&project, &format!("App\\Callables\\{name}Workflow"), &options(json!({}))).err().unwrap();

    assert_eq!(error.to_string(), reason);
}

#[test]
fn runtime_class_gives_the_stub_and_the_timer_of_the_facade() {
    assert_eq!(results("Runtime"), ["\"deploy\""]);
}

#[test]
fn stub_of_a_runtime_class_keeps_the_options_of_its_caller() {
    assert_eq!(results_with("LimitedStub", json!({ "lostAttempts": 1 })), ["\"deploy\"", "null"]);
}

#[test]
fn absent_callable_gives_the_method_after_coalesce() {
    assert_eq!(items("GivenCallable"), [5, 8]);
}

#[test]
fn property_keeps_a_callable() {
    assert_eq!(items("StoredCallables"), [5, 8, 10, 3]);
}

#[test]
fn callable_parameter_takes_a_callable() {
    assert_eq!(items("PassedCallables"), [-2, -16, -16, 4, -2]);
}

#[test]
fn local_variable_keeps_a_callable_after_coalesce() {
    assert_eq!(items("LocalCallables"), [8, 3]);
}

#[test]
fn coroutine_starts_from_a_callable() {
    assert_eq!(items("CoroutineCallables"), ["still", "still", "later", "still"]);
}

#[test]
fn condition_is_a_method() {
    assert_eq!(results("AwaitedMethod"), ["true"]);
}

#[test]
fn side_effect_is_a_method() {
    assert_eq!(items("RecordedMethod"), [3, 3]);
}

#[test]
fn compensation_is_a_callable() {
    assert_eq!(results("CompensationCallables"), ["null"]);
}

#[test]
fn array_that_no_code_calls_stays_an_array() {
    assert_eq!(items("CallableData"), ["run", "run"]);
}

#[test]
fn array_of_an_anonymous_class_stays_an_array() {
    assert_eq!(results("AnonymousData"), ["\"last3\""]);
}

#[test]
fn unknown_method_of_the_facade_is_refused() {
    check_refusal("AbsentFacade", "Unsupported call Workflow::absent() in AbsentFacadeWorkflow.php:21.");
}

#[test]
fn unknown_method_is_refused() {
    check_refusal("AbsentMethod", "The method App\\Callables\\AbsentMethodWorkflow::absent() does not exist in AbsentMethodWorkflow.php:18.");
}

#[test]
fn unknown_function_is_refused() {
    check_refusal("AbsentFunction", "The called closure is not known in AbsentFunctionWorkflow.php:20.");
}

#[test]
fn coroutine_of_a_facade_method_is_refused() {
    check_refusal("FacadeCoroutine", "Unsupported coroutine of Workflow::uuid() in FacadeCoroutineWorkflow.php:19.");
}

#[test]
fn private_method_is_not_a_coroutine() {
    check_refusal("PrivateCoroutine", "Unsupported coroutine of the type array in PrivateCoroutineWorkflow.php:17.");
}

#[test]
fn private_method_is_not_a_promise_callback() {
    check_refusal("PrivateCallback", "Unsupported promise callback in PrivateCallbackWorkflow.php:17.");
}

#[test]
fn private_method_is_not_a_callable_of_another_class() {
    check_refusal("PrivateMethodForOtherClass", "The type closure does not accept the type array in PrivateMethodForOtherClassWorkflow.php:16.");
}

#[test]
fn callable_that_code_reads_as_an_array_is_refused() {
    check_refusal("ReadCallable", "The called closure is not known in ReadCallableWorkflow.php:20.");
}

#[test]
fn argument_that_code_reads_as_a_text_is_refused() {
    check_refusal("ReadArgument", "The type closure does not accept the type string in ReadArgumentWorkflow.php:16.");
}

#[test]
fn changed_options_of_a_parameter_are_refused() {
    check_refusal("ChangedOptions", "The options are not constant in ChangedOptionsWorkflow.php:26.");
}

#[test]
fn callable_object_for_an_optional_parameter_is_refused() {
    check_refusal("CallableObject", "Unsupported callable that the model does not know in CallableObjectWorkflow.php:16.");
}

#[test]
fn unpacked_callable_for_an_optional_parameter_is_refused() {
    check_refusal("UnpackedCallable", "Unsupported callable that the model does not know in UnpackedCallableWorkflow.php:19.");
}
