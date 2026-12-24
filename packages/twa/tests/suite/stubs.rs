use crate::engines::checked;
use crate::support::everystate::Graph;
use crate::support::{options, replay, specification};
use serde_json::{Value, json};
use twa::Verdict;

fn errors(name: &str, settings: &Value) -> [Option<(Verdict, Vec<String>)>; 2] {
    let mut settings = settings.clone();
    settings["standard"] = json!(true);
    let class = format!("App\\Stubs\\{name}Workflow");
    ["model", "run"].map(|engine| {
        let outcome = checked(&class, &settings, engine).unwrap().into_iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap();
        (outcome.verdict != Verdict::Holds).then_some((outcome.verdict, outcome.values))
    })
}

fn replayed(name: &str, settings: &Value, paths: usize) {
    let class = format!("App\\Stubs\\{name}Workflow");
    let options = options(settings.clone());
    let specification = specification(&class, &options);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");

    let graph = specification.graph();
    let selected = Graph::paths(&graph);
    replay(&selected, &class, &options.arguments);
    assert_eq!(selected.len(), paths);
}

fn violated(status: &str, error: &str) -> Option<(Verdict, Vec<String>)> {
    Some((Verdict::Violated, vec![format!("status = {status}"), format!("PHP error = {error}")]))
}

fn refused_call(name: &str, settings: Value, paths: usize, error: &str) {
    let expected = violated("failed", error);

    assert_eq!(errors(name, &settings), [expected.clone(), expected]);
    replayed(name, &settings, paths);
}

#[test]
fn absent_method_of_an_activity_stub() {
    refused_call(
        "AbsentActivityMethod",
        json!({ "arguments": ["a"] }),
        1,
        "BadMethodCallException: The given stub class \"App\\Stubs\\TicketActivity\" does not contain an activity method named \"buy\" at workflows/Stubs/AbsentActivityMethodWorkflow.php:20",
    );
}

#[test]
fn method_of_an_activity_stub_in_other_letter_case() {
    refused_call(
        "OtherCaseActivityMethod",
        json!({ "arguments": ["a"] }),
        1,
        "BadMethodCallException: The given stub class \"App\\Stubs\\TicketActivity\" does not contain an activity method named \"Pay\" at workflows/Stubs/OtherCaseActivityMethodWorkflow.php:20",
    );
}

#[test]
fn absent_method_that_the_workflow_catches() {
    let error = "BadMethodCallException: The given stub class \"App\\Stubs\\TicketActivity\" does not contain an activity method named \"buy\" at workflows/Stubs/CaughtAbsentActivityMethodWorkflow.php:20";
    let settings = json!({ "arguments": ["a"] });

    assert_eq!(errors("CaughtAbsentActivityMethod", &settings), [violated("completed", error), None]);
    replayed("CaughtAbsentActivityMethod", &settings, 1);
}

#[test]
fn too_few_arguments_of_an_activity() {
    let error = "ArgumentCountError: Too few arguments to function App\\Stubs\\TicketActivity::pay(), 1 passed and exactly 2 expected. The activity raises this error, not this workflow. The call is at workflows/Stubs/FewActivityArgumentsWorkflow.php:20";
    let settings = json!({ "arguments": ["a"], "failures": { "Ticket.pay": ["failed"] } });

    assert_eq!(errors("FewActivityArguments", &settings), [violated("running", error), None]);
    replayed("FewActivityArguments", &settings, 2);
}

#[test]
fn activity_argument_with_a_default_value() {
    let settings = json!({ "arguments": ["a"] });

    assert_eq!(errors("DefaultActivityArgument", &settings), [None, None]);
    replayed("DefaultActivityArgument", &settings, 1);
}

#[test]
fn named_argument_of_a_parameter_that_has_a_value() {
    refused_call(
        "ConflictingActivityArgument",
        json!({ "arguments": ["a"] }),
        1,
        "InvalidArgumentException: Parameter #0 $id of App\\Stubs\\TicketActivity::pay() received two conflicting arguments - named and positional. at workflows/Stubs/ConflictingActivityArgumentWorkflow.php:20",
    );
}

#[test]
fn more_arguments_than_parameters() {
    refused_call(
        "ExtraActivityArgument",
        json!({ "arguments": ["a"] }),
        1,
        "InvalidArgumentException: Too many arguments passed to App\\Stubs\\TicketActivity::pay(): defined 2, got 3. at workflows/Stubs/ExtraActivityArgumentWorkflow.php:20",
    );
}

#[test]
fn named_arguments_without_a_required_argument() {
    refused_call(
        "MissingActivityArgument",
        json!({}),
        1,
        "InvalidArgumentException: Missing argument `id`. at workflows/Stubs/MissingActivityArgumentWorkflow.php:20",
    );
}

#[test]
fn absent_method_of_a_child_stub_before_the_start() {
    refused_call(
        "AbsentChildMethod",
        json!({}),
        1,
        "BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow method named \"start\" at workflows/Stubs/AbsentChildMethodWorkflow.php:20",
    );
}

#[test]
fn absent_method_of_a_child_stub_after_the_start() {
    refused_call(
        "AbsentChildSignal",
        json!({}),
        1,
        "BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow or signal method named \"open\" at workflows/Stubs/AbsentChildSignalWorkflow.php:20",
    );
}

#[test]
fn query_of_a_child_stub() {
    refused_call(
        "ChildQuery",
        json!({}),
        1,
        "BadMethodCallException: The method named \"count\" (count) cannot be executed from a child workflow stub. Only workflow and signal methods are allowed at workflows/Stubs/ChildQueryWorkflow.php:19",
    );
}

#[test]
fn second_run_of_a_child_stub() {
    let error = |place: &str| {
        let message = "BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow or signal method named \"run\"";
        violated("failed", &format!("{message} at {place}"))
    };
    let settings = json!({ "results": { "Child": ["done"] } });

    assert_eq!(
        errors("SecondChildRun", &settings),
        [
            error("workflows/Stubs/SecondChildRunWorkflow.php:19 or workflows/Stubs/SecondChildRunWorkflow.php:21"),
            error("workflows/Stubs/SecondChildRunWorkflow.php:21")
        ]
    );
    replayed("SecondChildRun", &settings, 2);
}

#[test]
fn too_few_arguments_of_a_child_workflow() {
    let error = "ArgumentCountError: Too few arguments to function App\\ChildWorkflow::run(), 0 passed and exactly 1 expected. The called workflow raises this error, not this workflow. The call is at workflows/Stubs/FewChildArgumentsWorkflow.php:20";
    let settings = json!({ "results": { "Child": ["done"] } });

    assert_eq!(errors("FewChildArguments", &settings), [violated("running", error), None]);
    replayed("FewChildArguments", &settings, 2);
}

#[test]
fn absent_method_of_an_external_stub() {
    refused_call(
        "AbsentExternalSignal",
        json!({}),
        1,
        "BadMethodCallException: External workflows only support signal methods, however the called method named \"open\" of external workflow \"App\\ChildWorkflow\" is not valid signal method. at workflows/Stubs/AbsentExternalSignalWorkflow.php:21",
    );
}

#[test]
fn absent_method_of_a_nexus_stub() {
    refused_call(
        "AbsentNexusOperation",
        json!({}),
        1,
        "BadMethodCallException: Nexus service \"App\\Identity\\OfferService\" has no operation method \"accept\". Did you forget the #[Operation] attribute on the method? at workflows/Stubs/AbsentNexusOperationWorkflow.php:21",
    );
}

#[test]
fn absent_method_of_a_continuation_stub() {
    refused_call(
        "AbsentContinuationMethod",
        json!({}),
        1,
        "BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow method named \"start\" at workflows/Stubs/AbsentContinuationMethodWorkflow.php:18",
    );
}
