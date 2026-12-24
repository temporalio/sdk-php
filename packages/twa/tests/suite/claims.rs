use crate::engines::checked;
use crate::support::options;
use serde_json::{Value, json};
use twa::{Model, Outcome, Project, Verdict};

const NO_ERROR: &str = "StandardNoPhpError";
const CAN_FINISH: &str = "StandardCanFinish";
const FINISHES: &str = "StandardFinishes";

fn outcome_of(name: &str, class: &str, settings: Value, engine: &str) -> Outcome {
    let mut settings = settings;
    settings["standard"] = json!(true);

    checked(class, &settings, engine).unwrap().into_iter().find(|outcome| outcome.check == name).unwrap()
}

fn answer(outcome: Outcome) -> (Verdict, Option<String>) {
    (outcome.verdict, outcome.message)
}

fn listed(assumptions: &[String]) -> String {
    let (last, others) = assumptions.split_last().unwrap();

    format!("{} and {last}", others.join(", "))
}

fn unproven(assumption: &str) -> (Verdict, Option<String>) {
    let message = format!("No run raises a PHP error that the model knows. The check holds if {assumption}.");

    (Verdict::Undetermined, Some(message))
}

#[test]
fn call_that_can_raise_an_error_leaves_the_error_check_undetermined() {
    let real = outcome_of(NO_ERROR, "App\\Claims\\ChunkWorkflow", json!({ "arguments": [true], "results": { "order": ["abc"] } }), "run");
    let model = outcome_of(NO_ERROR, "App\\Claims\\ChunkWorkflow", json!({ "arguments": [true] }), "model");

    assert_eq!(real.verdict, Verdict::Violated);
    assert_eq!(answer(model), unproven("the call of array_chunk() in ChunkWorkflow.php:20 raises no PHP error"));
}

#[test]
fn call_that_no_run_reaches_keeps_the_error_check() {
    let outcome = outcome_of(NO_ERROR, "App\\Claims\\ChunkWorkflow", json!({ "arguments": [false] }), "model");

    assert_eq!(outcome.assumptions.len(), 1);
    assert_eq!(answer(outcome), (Verdict::Holds, None));
}

#[test]
fn call_that_can_raise_an_error_keeps_the_other_checks() {
    let outcome = outcome_of(FINISHES, "App\\Claims\\ChunkWorkflow", json!({ "arguments": [true] }), "model");

    assert_eq!(outcome.assumptions.len(), 1);
    assert_eq!(answer(outcome), (Verdict::Holds, None));
}

#[test]
fn call_without_source_leaves_the_error_check_undetermined() {
    let outcome = outcome_of(NO_ERROR, "App\\Run\\ConfigFunctionWorkflow", json!({ "arguments": ["name"] }), "model");

    let assumptions = [18, 19].map(|line| format!("the call of config() in ConfigFunctionWorkflow.php:{line} raises no PHP error"));
    assert_eq!(answer(outcome), unproven(&listed(&assumptions)));
}

#[test]
fn unknown_value_in_a_typed_place_leaves_the_error_check_undetermined() {
    let real = outcome_of(NO_ERROR, "App\\Claims\\FittingWorkflow", json!({ "results": { "order": ["abc"] } }), "run");
    let model = outcome_of(NO_ERROR, "App\\Claims\\FittingWorkflow", json!({}), "model");

    assert_eq!(real.verdict, Verdict::Violated);
    assert_eq!(answer(model), unproven("the value of the property App\\Claims\\FittingWorkflow::$count in FittingWorkflow.php:19 fits the type int"));
}

#[test]
fn call_in_an_await_leaves_the_error_check_undetermined() {
    let outcome = outcome_of(NO_ERROR, "App\\Claims\\AwaitedChunkWorkflow", json!({}), "model");

    assert_eq!(answer(outcome), unproven("the call of array_chunk() in AwaitedChunkWorkflow.php:19 raises no PHP error"));
}

#[test]
fn call_in_a_query_leaves_the_error_check_undetermined() {
    let rules = json!({ "Rule": { "never": { "equals": [{ "query": "chunks" }, { "value": 1 }] } } });
    let outcome = outcome_of(NO_ERROR, "App\\Claims\\QueriedChunkWorkflow", json!({ "rules": rules }), "model");

    assert_eq!(answer(outcome), unproven("the call of array_chunk() in QueriedChunkWorkflow.php:26 raises no PHP error"));
}

#[test]
fn error_in_an_argument_of_the_options_stops_the_run() {
    let forms = [
        "activity",
        "untyped stub",
        "stub",
        "stub without a use",
        "retry options",
        "nested retry options",
        "local activity",
        "child",
        "child stub",
        "continue as new",
        "nexus",
        "timer",
        "await",
        "await interval",
        "side effect",
        "helper",
        "choice",
    ];
    for form in forms {
        let outcome = outcome_of(NO_ERROR, "App\\Claims\\OptionErrorsWorkflow", json!({ "arguments": [form] }), "model");

        assert_eq!(outcome.verdict, Verdict::Violated, "{form}");
    }
}

#[test]
fn unknown_argument_of_the_options_leaves_the_error_check_undetermined() {
    let assumptions = [
        "the call of config() in UnknownOptionWorkflow.php:22 raises no PHP error",
        "the call of config() in UnknownOptionWorkflow.php:23 raises no PHP error",
        "the value of the argument $taskQueue of Temporal\\Activity\\ActivityOptions::withTaskQueue() in UnknownOptionWorkflow.php:23 fits the type ?string",
    ];

    let outcome = outcome_of(NO_ERROR, "App\\Claims\\UnknownOptionWorkflow", json!({}), "model");
    assert_eq!(answer(outcome), unproven(&listed(&assumptions.map(String::from))));
}

#[test]
fn error_in_the_options_of_a_stub_in_the_constructor_stops_the_run() {
    let outcome = outcome_of(NO_ERROR, "App\\Claims\\ConstructedOptionsWorkflow", json!({}), "model");
    let error = "PHP error = DivisionByZeroError: Division by zero at workflows/Claims/ConstructedOptionsWorkflow.php:23";

    assert_eq!((outcome.verdict, outcome.values), (Verdict::Violated, vec!["status = stuck".into(), error.into()]));
}

#[test]
fn branch_on_unknown_data_in_the_options_is_an_assumption_only_when_the_code_has_no_effect() {
    let form = |name: &str| {
        let settings = json!({ "arguments": [name], "standard": true });
        let outcomes = checked("App\\Options\\CalculatedOptionsWorkflow", &settings, "model").unwrap();

        outcomes.into_iter().map(|outcome| outcome.verdict).collect::<Vec<_>>()
    };
    use Verdict::{Holds, Possible, Undetermined};

    assert_eq!(form("pure"), [Holds, Holds, Holds, Undetermined, Holds, Holds]);
    assert_eq!(form("choice"), [Holds, Holds, Holds, Undetermined, Holds, Holds]);
    assert_eq!(form("write"), [Holds, Holds, Holds, Undetermined, Holds, Possible]);
    assert_eq!(form("throw"), [Possible, Possible, Holds, Possible, Holds, Possible]);
    assert_eq!(form("endless"), [Possible, Undetermined, Undetermined, Undetermined, Undetermined, Possible]);
}

fn counter(name: &str, messages: usize, engine: &str) -> (Verdict, Option<String>) {
    answer(outcome_of(name, "App\\Claims\\CounterWorkflow", json!({ "signals": { "add": [[]] }, "maxMessages": messages }), engine))
}

#[test]
fn run_that_waits_after_the_last_message_leaves_the_finish_checks_undetermined() {
    let undetermined = |message: &str| (Verdict::Undetermined, Some(message.to_string()));
    let can_finish = undetermined(
        "No run of the workflow finishes before the bound maxMessages = 2 stopped a run. A larger maxMessages helps only when a fixed number of messages ends the run.",
    );
    let finishes = undetermined(
        "A run is still open after the bound maxMessages = 2 stopped the messages. A larger maxMessages helps only when a fixed number of messages ends the run.",
    );

    assert_eq!(counter(CAN_FINISH, 2, "model"), can_finish);
    assert_eq!(counter(CAN_FINISH, 2, "run"), can_finish);
    assert_eq!(counter(FINISHES, 2, "model"), finishes);
    assert_eq!(counter(FINISHES, 2, "run"), finishes);
}

#[test]
fn messages_that_end_each_run_keep_the_finish_checks() {
    assert_eq!(counter(CAN_FINISH, 4, "model"), (Verdict::Holds, None));
    assert_eq!(counter(CAN_FINISH, 4, "run"), (Verdict::Holds, None));
    assert_eq!(counter(FINISHES, 4, "model"), (Verdict::Holds, None));
    assert_eq!(counter(FINISHES, 4, "run"), (Verdict::Holds, None));
}

fn finishes(class: &str, messages: Value) -> Verdict {
    outcome_of(FINISHES, class, messages, "model").verdict
}

#[test]
fn each_message_of_the_world_arrives_without_a_bound_of_the_user() {
    let updates = json!({ "set": [[-1], [0], [3]] });
    let class = "App\\Claims\\PositiveUpdateWorkflow";

    assert_eq!(finishes(class, json!({ "updates": updates })), Verdict::Holds);
    assert_eq!(finishes(class, json!({ "updates": updates, "maxMessages": 1 })), Verdict::Undetermined);
}

#[test]
fn run_that_is_open_after_each_message_leaves_the_check_undetermined() {
    assert_eq!(finishes("App\\Claims\\CounterWorkflow", json!({ "signals": { "add": [[]] } })), Verdict::Undetermined);
    assert_eq!(finishes("App\\Claims\\PositiveUpdateWorkflow", json!({ "updates": { "set": [[-1], [0]] } })), Verdict::Undetermined);
}

#[test]
fn message_that_arrives_again_can_leave_the_check_undetermined() {
    assert_eq!(finishes("App\\Claims\\SumWorkflow", json!({ "signals": { "add": [[1], [2]] } })), Verdict::Undetermined);
}

#[test]
fn run_that_no_message_can_change_does_not_finish() {
    let settings = || json!({ "signals": { "exit": [[]] }, "maxMessages": 0 });

    assert_eq!(outcome_of(CAN_FINISH, "App\\Semantics\\RunningHandlerWorkflow", json!({}), "model").verdict, Verdict::Violated);
    assert_eq!(outcome_of(CAN_FINISH, "App\\SignalWorkflow", settings(), "model").verdict, Verdict::Undetermined);
}

fn lost_attempt(class: &str, activity: &str, calls: usize) -> Outcome {
    let rules = json!({ "OneAttempt": { "never": { "greater": [{ "executed": activity }, { "value": calls }] } } });

    checked(class, &json!({ "lostAttempts": 1, "rules": rules }), "model").unwrap().remove(0)
}

#[test]
fn lost_attempt_with_an_unknown_retry_limit_is_a_choice() {
    let outcome = lost_attempt("App\\Unsupported\\UnknownRetryLimitWorkflow", "pay", 1);
    let message = "The rule OneAttempt is violated. The run takes a branch on data that the model does not know: the retry limit of pay permits another attempt is true in workflows/Unsupported/UnknownRetryLimitWorkflow.php:23. Give a constant retry limit.";

    assert_eq!(answer(outcome), (Verdict::Possible, Some(message.into())));
}

#[test]
fn lost_attempt_can_be_the_last_attempt_of_an_unknown_retry_limit() {
    let settings = json!({ "lostAttempts": 1, "failures": { "pay": [] }, "rules": { "Pays": { "never": { "status": "failed" } } } });
    let outcome = checked("App\\Unsupported\\UnknownRetryLimitWorkflow", &settings, "model").unwrap().remove(0);
    let message = "The rule Pays is violated. The run takes a branch on data that the model does not know: the retry limit of pay permits another attempt is false in workflows/Unsupported/UnknownRetryLimitWorkflow.php:23. Give a constant retry limit.";

    assert_eq!(answer(outcome), (Verdict::Possible, Some(message.into())));
}

#[test]
fn lost_attempt_with_a_known_retry_limit_is_no_choice() {
    assert_eq!(answer(lost_attempt("App\\Semantics\\RetryLimitWorkflow", "withdraw", 2)).0, Verdict::Violated);
    assert_eq!(answer(lost_attempt("App\\Semantics\\ConstantRetryLimitWorkflow", "pay", 1)).0, Verdict::Holds);
}

fn verdicts(class: &str, rule: Value) -> Vec<(String, Verdict)> {
    let outcomes = checked(class, &json!({ "rules": { "Rule": rule }, "maxOperations": 8 }), "model").unwrap();

    outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict)).collect()
}

#[test]
fn condition_and_goal_that_only_a_choice_reaches_are_possible() {
    let shipped = json!({ "started": "ship" });
    let refunded = json!({ "started": "refund" });
    let condition = json!({ "when": { "condition": refunded, "then": { "not": shipped } } });
    let goal = json!({ "eventually": refunded });

    assert_eq!(verdicts("App\\Branches\\PriceWorkflow", condition), [("Rule".into(), Verdict::Holds), ("RuleApplies".into(), Verdict::Possible)]);
    assert_eq!(verdicts("App\\Branches\\PriceWorkflow", goal), [("Rule".into(), Verdict::Possible), ("RuleReaches".into(), Verdict::Possible)]);
}

#[test]
fn loop_bound_leaves_each_check_without_a_run_undetermined() {
    let third = json!({ "equals": [{ "calls": "ship" }, { "value": 3 }] });
    let condition = json!({ "when": { "condition": third, "then": "finished" } });
    let class = "App\\Branches\\ForWorkflow";

    assert_eq!(verdicts(class, json!({ "never": third })), [("Rule".into(), Verdict::Undetermined)]);
    assert_eq!(verdicts(class, json!({ "reachable": third })), [("Rule".into(), Verdict::Undetermined)]);
    assert_eq!(verdicts(class, condition), [("Rule".into(), Verdict::Undetermined), ("RuleApplies".into(), Verdict::Undetermined)]);
}

#[test]
fn each_form_of_an_assumption_about_an_error_leaves_the_error_check_undetermined() {
    let place = |line: u32| format!("AssumedErrorsWorkflow.php:{line}");
    let raises = |form: &'static str, code: &str, line: u32| (form, format!("{code} in {} raises no PHP error", place(line)));
    let fits = |form: &'static str, value: &str, line: u32, kind: &str| (form, format!("the value of the {value} in {} fits the type {kind}", place(line)));
    let forms = [
        raises("binary", "the operator +", 26),
        raises("unary", "the operator -", 28),
        raises("compound", "the operator *", 31),
        raises("division", "the operator /", 34),
        raises("shift", "the operator <<", 36),
        raises("constructor", "new DateTimeImmutable()", 38),
        raises("method", "the call of modify()", 40),
        raises("static method", "the call of parse()", 42),
        raises("timer", "the timer", 44),
        raises("unset", "unset()", 47),
        raises("function", "the call of array_chunk()", 50),
        raises("no source", "the call of config()", 52),
        raises("accepted", "the call of strlen()", 54),
        raises("count", "the call of count()", 56),
        raises("format", "the call of sprintf()", 58),
        raises("enum", "Suit::from()", 60),
        raises("static number", "the change of the static value", 62),
        raises("static array", "the write to the static value", 65),
        fits("property", "property App\\Claims\\AssumedErrorsWorkflow::$count", 68, "int"),
        fits("argument", "argument $number of App\\Claims\\AssumedErrorsWorkflow::twice()", 71, "int"),
        raises("argument", "the operator *", 87),
        fits("callback", "argument $row of a promise callback", 73, "array"),
        raises("object", "the change of the object", 76),
        raises("class", "the call of new ReflectionClass()", 79),
    ];
    let assumptions = forms.clone().map(|(_, assumption)| assumption);
    for (form, _) in forms {
        let outcome = outcome_of(NO_ERROR, "App\\Claims\\AssumedErrorsWorkflow", json!({ "arguments": [form] }), "model");

        assert_eq!(answer(outcome), unproven(&listed(&assumptions)), "{form}");
    }
}

#[test]
fn each_assumption_of_a_test_workflow_about_an_error_is_in_the_model() {
    let directory = crate::support::project();
    let project = Project::open(&directory).unwrap();
    let mut files = vec![directory.join("workflows")];
    let mut is_checked = false;
    while let Some(file) = files.pop() {
        if file.is_dir() {
            files.extend(std::fs::read_dir(&file).unwrap().map(|entry| entry.unwrap().path()));
            continue;
        }
        let class = file.with_extension("").strip_prefix(directory.join("workflows")).unwrap().to_str().unwrap().replace('/', "\\");
        let Ok(model) = Model::convert(&project, &format!("App\\{class}"), &options(json!({ "standard": true }))) else { continue };
        if model.assumptions.iter().any(|assumption| assumption.contains("It assumes that") || assumption.contains("and assumes that")) {
            is_checked = true;
            assert!(model.module.contains("Assume("), "{class} {:?}", model.assumptions);
        }
        assert!(!model.assumptions.iter().any(|assumption| assumption.contains("Prelude.php")), "{class} {:?}", model.assumptions);
    }

    assert!(is_checked);
}
