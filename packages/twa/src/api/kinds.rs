use crate::api::limits::{
    Attempts, Limits,
    Operation::{self, Activity, Child, External, Local, Nexus},
};
use crate::implementation::FinalFailure;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Application(bool),
    Timeout(i64),
    Plain(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Class {
    Certain,
    Possible(&'static str),
    Impossible,
}

enum Proof {
    History(&'static [&'static str]),
    Source(&'static str),
}

struct Row {
    operation: Operation,
    shape: Shape,
    options: &'static str,
    applies: fn(&Limits) -> bool,
    class: Class,
    proof: Proof,
}

use Class::{Certain, Impossible, Possible};
use Proof::{History, Source};
use Shape::{Application, Plain, Timeout};

const START_TO_CLOSE: &str = "StartToClose";
const SCHEDULE_TO_START: &str = "ScheduleToStart";
const SCHEDULE_TO_CLOSE: &str = "ScheduleToClose";
const HEARTBEAT: &str = "Heartbeat";
pub const TIMEOUTS: [(i64, &str); 4] = [(1, START_TO_CLOSE), (2, SCHEDULE_TO_START), (3, SCHEDULE_TO_CLOSE), (4, HEARTBEAT)];

const FINAL_THROWN: &str = "The implementation throws it";
const FINAL_NEVER_THROWN: &str = "The tool reads the whole implementation, and it does not throw it";
const ALWAYS: &str = "each";
const ELSE: &str = "other";
const RUN_TIMEOUT: &str = "a run timeout of the client";
const EACH_ATTEMPT_IN_THE_WINDOW: &str = "attempts that all end in the ScheduleToClose timeout";
const LATE_ATTEMPT: &str = "an attempt that starts late in the ScheduleToClose timeout";
const FINAL_EXCEPTION: &str = "an exception of nonRetryableExceptions";
const FINAL_CODE: &str = "an implementation that throws it with nonRetryable";
const LARGE_DATA: &str = "a failure or a result above the size limit of the server";
const LOCAL_CODE: &str = "a local activity that throws it";
const CHILD_CODE: &str = "a child workflow that ends with it";
const NO_RETRY: &str = "an end of the retries of the child workflow";
const HANDLER_CODE: &str = "a Nexus handler that gives it";
const NO_HISTORY: &str = "a server that gives it, and no history shows this";

const fn row(operation: Operation, shape: Shape, options: &'static str, applies: fn(&Limits) -> bool, class: Class, proof: Proof) -> Row {
    Row { operation, shape, options, applies, class, proof }
}

fn each(_: &Limits) -> bool {
    true
}

fn has_a_window(limits: &Limits) -> bool {
    limits.get(SCHEDULE_TO_CLOSE).is_some()
}

fn has_no_window(limits: &Limits) -> bool {
    !has_a_window(limits)
}

fn has_an_attempt_limit(limits: &Limits) -> bool {
    matches!(limits.attempts, Attempts::Exactly(_))
}

fn has_no_attempt_limit(limits: &Limits) -> bool {
    !has_an_attempt_limit(limits)
}

fn has_one_attempt(limits: &Limits) -> bool {
    limits.attempts == Attempts::Exactly(1)
}

fn ends_before_the_window(limits: &Limits, timeout: &str) -> bool {
    limits.get(timeout).is_some_and(|duration| limits.get(SCHEDULE_TO_CLOSE).is_none_or(|window| duration < window))
}

fn never_ends_the_attempt(limits: &Limits) -> bool {
    !ends_before_the_window(limits, START_TO_CLOSE)
}

fn never_misses_a_heartbeat(limits: &Limits) -> bool {
    !ends_before_the_window(limits, HEARTBEAT) || limits.get(START_TO_CLOSE).is_some_and(|attempt| limits.get(HEARTBEAT) >= Some(attempt))
}

fn is_the_last_attempt(limits: &Limits) -> bool {
    has_one_attempt(limits) || has_no_window(limits)
}

fn has_a_queue_limit(limits: &Limits) -> bool {
    limits.get(SCHEDULE_TO_START).is_some() || has_a_window(limits)
}

fn has_one_attempt_and_no_window(limits: &Limits) -> bool {
    has_one_attempt(limits) && has_no_window(limits)
}

fn outlasts_the_window(limits: &Limits) -> bool {
    limits.get(SCHEDULE_TO_START).is_none() || has_no_attempt_limit(limits) || never_ends_the_attempt(limits)
}

fn start_and_attempt_fit(limits: &Limits) -> bool {
    match (limits.get(SCHEDULE_TO_START), limits.get(START_TO_CLOSE), limits.get(SCHEDULE_TO_CLOSE)) {
        (Some(start), Some(attempt), Some(window)) => start + attempt < window,
        _ => false,
    }
}

fn one_attempt_fits(limits: &Limits) -> bool {
    has_one_attempt(limits) && start_and_attempt_fit(limits)
}

fn has_a_whole_limit(limits: &Limits) -> bool {
    limits.get("WorkflowExecution").is_some()
}

fn has_a_run_limit(limits: &Limits) -> bool {
    limits.get("WorkflowRun").is_some()
}

fn retries_each_run(limits: &Limits) -> bool {
    has_a_run_limit(limits) && limits.attempts == Attempts::Unlimited
}

fn has_a_start_limit(limits: &Limits) -> bool {
    limits.get(SCHEDULE_TO_START).is_some()
}

fn has_final_exceptions(limits: &Limits) -> bool {
    !limits.final_exceptions.is_empty()
}

fn throws_a_final_exception(limits: &Limits) -> bool {
    limits.final_exceptions.iter().flatten().any(|name| limits.thrown.types.contains(name))
}

fn throws_a_final_failure(limits: &Limits) -> bool {
    limits.thrown.final_failure == FinalFailure::Thrown
}

fn throws_no_final_failure(limits: &Limits) -> bool {
    limits.thrown.final_failure == FinalFailure::Never
}

const ROWS: &[Row] = &[
    row(Activity, Application(true), FINAL_THROWN, throws_a_final_failure, Certain, History(&["a-application"])),
    row(Activity, Application(true), FINAL_NEVER_THROWN, throws_no_final_failure, Impossible, Source("server `retry_policy.go`")),
    row(Activity, Application(true), ELSE, each, Possible(FINAL_CODE), Source("server `retry_policy.go`")),
    row(
        Activity,
        Application(false),
        "`maximumAttempts` is above 0",
        has_an_attempt_limit,
        Certain,
        History(&["a-plain", "a-absent", "a-exit", "a-retry-twice"]),
    ),
    row(Activity, Application(false), "ScheduleToClose is set", has_a_window, Certain, History(&["r-window-ends"])),
    row(
        Activity,
        Application(false),
        "`nonRetryableExceptions` names a class or a type that the implementation throws",
        throws_a_final_exception,
        Certain,
        Source("server `retry_policy.go`"),
    ),
    row(
        Activity,
        Application(false),
        "`nonRetryableExceptions` is not empty",
        has_final_exceptions,
        Possible(FINAL_EXCEPTION),
        Source("server `mutable_state_impl.go`"),
    ),
    row(Activity, Application(false), ELSE, each, Possible(RUN_TIMEOUT), History(&["r-run-ends"])),
    row(
        Activity,
        Timeout(1),
        "StartToClose is not set, or ScheduleToClose is not longer",
        never_ends_the_attempt,
        Impossible,
        History(&["r-start-over", "r-start-equal", "a-window-only-once"]),
    ),
    row(Activity, Timeout(1), "`maximumAttempts` is not set", has_no_attempt_limit, Impossible, History(&["a-s2c-window", "r-run-times-out"])),
    row(
        Activity,
        Timeout(1),
        "`maximumAttempts` is 1, or ScheduleToClose is not set",
        is_the_last_attempt,
        Certain,
        History(&["a-s2c-once", "a-window-once", "r-heartbeat-over", "r-heartbeat-equal", "r-heartbeat-beats", "r-short-all"]),
    ),
    row(Activity, Timeout(1), ELSE, each, Possible(EACH_ATTEMPT_IN_THE_WINDOW), Source("server `workflow/retry.go`")),
    row(Activity, Timeout(2), "ScheduleToStart or ScheduleToClose is set", has_a_queue_limit, Certain, History(&["a-queue-start", "a-queue-window"])),
    row(Activity, Timeout(2), ELSE, each, Impossible, Source("server `activity/validator.go`")),
    row(Activity, Timeout(3), "`maximumAttempts` is 1, and ScheduleToClose is not set", has_one_attempt_and_no_window, Impossible, History(&["r-run-once"])),
    row(Activity, Timeout(3), "ScheduleToClose is not set", has_no_window, Possible(RUN_TIMEOUT), History(&["r-run-times-out"])),
    row(
        Activity,
        Timeout(3),
        "ScheduleToStart or `maximumAttempts` is not set, or StartToClose is not set or not shorter than ScheduleToClose",
        outlasts_the_window,
        Certain,
        History(&["a-s2c-window", "a-window-only-once", "a-heartbeat-window", "a-retry-window", "r-start-over", "r-start-equal", "r-third"]),
    ),
    row(
        Activity,
        Timeout(3),
        "`maximumAttempts` is 1, and ScheduleToStart plus StartToClose is shorter than ScheduleToClose",
        one_attempt_fits,
        Impossible,
        History(&["r-short-all"]),
    ),
    row(Activity, Timeout(3), ELSE, each, Possible(LATE_ATTEMPT), Source("server `timer_queue_active_task_executor.go`")),
    row(
        Activity,
        Timeout(4),
        "Heartbeat is not set, or StartToClose or ScheduleToClose is not longer",
        never_misses_a_heartbeat,
        Impossible,
        History(&["r-heartbeat-over", "r-heartbeat-equal"]),
    ),
    row(Activity, Timeout(4), "`maximumAttempts` is not set", has_no_attempt_limit, Impossible, History(&["a-heartbeat-window"])),
    row(Activity, Timeout(4), "`maximumAttempts` is 1, or ScheduleToClose is not set", is_the_last_attempt, Certain, History(&["a-heartbeat-once"])),
    row(Activity, Timeout(4), ELSE, each, Possible(EACH_ATTEMPT_IN_THE_WINDOW), Source("server `workflow/retry.go`")),
    row(Activity, Plain("ServerFailure"), ALWAYS, each, Possible(LARGE_DATA), History(&["a-large"])),
    row(Local, Application(true), FINAL_THROWN, throws_a_final_failure, Certain, History(&["l-application"])),
    row(Local, Application(true), FINAL_NEVER_THROWN, throws_no_final_failure, Impossible, Source("Go SDK `internal_task_handlers.go`")),
    row(Local, Application(true), ELSE, each, Possible(FINAL_CODE), Source("Go SDK `internal_task_handlers.go`")),
    row(Local, Application(false), ALWAYS, each, Certain, History(&["l-plain"])),
    row(
        Local,
        Timeout(1),
        "StartToClose is set, and ScheduleToClose is longer or not set",
        |limits| !never_ends_the_attempt(limits),
        Certain,
        History(&["l-s2c", "l-both"]),
    ),
    row(Local, Timeout(1), ELSE, each, Impossible, History(&["l-window"])),
    row(Local, Timeout(3), "ScheduleToClose is not set", has_no_window, Impossible, History(&["l-s2c"])),
    row(Local, Timeout(3), "StartToClose is not set, or is not shorter than ScheduleToClose", never_ends_the_attempt, Certain, History(&["l-window"])),
    row(Local, Timeout(3), ELSE, each, Possible(LATE_ATTEMPT), Source("Go SDK `internal_task_pollers.go`")),
    row(Local, Plain("CanceledFailure"), ALWAYS, each, Possible(LOCAL_CODE), History(&["l-canceled"])),
    row(Child, Application(false), ALWAYS, each, Possible(CHILD_CODE), History(&["c-exists"])),
    row(Child, Application(true), ALWAYS, each, Possible(CHILD_CODE), History(&["c-application"])),
    row(Child, Plain("ActivityFailure"), ALWAYS, each, Possible(CHILD_CODE), History(&["c-activity"])),
    row(Child, Plain("ChildWorkflowFailure"), ALWAYS, each, Possible(CHILD_CODE), History(&["c-child"])),
    row(Child, Plain("NexusOperationFailure"), ALWAYS, each, Possible(CHILD_CODE), Source("Go SDK `failure_converter.go`")),
    row(Child, Timeout(1), "WorkflowExecution is set", has_a_whole_limit, Certain, History(&["c-whole-timeout"])),
    row(
        Child,
        Timeout(1),
        "WorkflowRun is set, and the retry options have no `maximumAttempts`",
        retries_each_run,
        Possible(NO_RETRY),
        Source("server `timer_queue_active_task_executor.go`"),
    ),
    row(Child, Timeout(1), "WorkflowRun is set", has_a_run_limit, Certain, History(&["c-run-timeout"])),
    row(Child, Timeout(1), ELSE, each, Impossible, Source("server `timer_queue_active_task_executor.go`")),
    row(Child, Plain("TerminatedFailure"), ALWAYS, each, Certain, History(&["c-terminated-by-hand"])),
    row(Child, Plain("CanceledFailure"), ALWAYS, each, Certain, History(&["c-cancelled-by-hand"])),
    row(Nexus, Plain("HandlerException"), ALWAYS, each, Certain, History(&["n-badRequest", "n-operation"])),
    row(Nexus, Application(false), ALWAYS, each, Possible(HANDLER_CODE), Source("Go SDK `failure_converter.go`")),
    row(Nexus, Application(true), ALWAYS, each, Possible(HANDLER_CODE), History(&["n-failed", "n-async-fails"])),
    row(
        Nexus,
        Timeout(1),
        "StartToClose is set, and ScheduleToClose is longer or not set",
        |limits| !never_ends_the_attempt(limits),
        Certain,
        History(&["n-async-timeout"]),
    ),
    row(Nexus, Timeout(1), ELSE, each, Impossible, History(&["n-retries"])),
    row(Nexus, Timeout(2), "ScheduleToStart is set", has_a_start_limit, Possible(NO_HISTORY), Source("server `task_handler_helpers.go`")),
    row(Nexus, Timeout(2), ELSE, each, Impossible, History(&["n-async-timeout"])),
    row(Nexus, Timeout(3), "ScheduleToClose is not set", has_no_window, Impossible, History(&["n-async-timeout"])),
    row(
        Nexus,
        Timeout(3),
        "ScheduleToStart plus StartToClose is shorter than ScheduleToClose",
        start_and_attempt_fit,
        Possible(NO_HISTORY),
        Source("server `task_handler_helpers.go`"),
    ),
    row(Nexus, Timeout(3), ELSE, each, Certain, History(&["n-retries"])),
    row(Nexus, Plain("TerminatedFailure"), ALWAYS, each, Possible(HANDLER_CODE), Source("acceptance test `AsyncFailureTest` of the SDK")),
    row(Nexus, Plain("CanceledFailure"), ALWAYS, each, Possible(HANDLER_CODE), History(&["n-canceled"])),
    row(Nexus, Plain("ServerFailure"), ALWAYS, each, Possible(NO_HISTORY), Source("server `task_handler_helpers.go`")),
    row(External, Application(false), ALWAYS, each, Certain, Source("Go SDK `failure_converter.go`")),
];

pub struct Permitted {
    pub shape: Shape,
    pub need: Option<String>,
}

fn class(shape: Shape, limits: &Limits) -> Class {
    let mut rows = ROWS.iter().filter(|row| row.operation == limits.operation && row.shape == shape);

    rows.find(|row| (row.applies)(limits)).map_or(Impossible, |row| row.class)
}

fn explained(need: &str, limits: &Limits) -> String {
    match &limits.thrown.final_failure {
        FinalFailure::Unknown(reason) if need == FINAL_CODE => format!("{need}, and {reason}"),
        _ => need.into(),
    }
}

pub fn permitted(limits: &Limits) -> Vec<Permitted> {
    let concrete = limits.concrete();
    let mut shapes: Vec<Shape> = ROWS.iter().filter(|row| row.operation == limits.operation).map(|row| row.shape).collect();
    shapes.dedup();
    let of = |shape| {
        let mut classes: Vec<_> = concrete.iter().map(|limits| class(shape, limits)).collect();
        classes.dedup();
        let need = match classes[..] {
            [Certain] => None,
            [Possible(need)] => Some(explained(need, limits)),
            _ if classes.iter().all(|class| *class == Impossible) => return None,
            _ => Some(format!("a value of {} that permits it", limits.unknown_options().join(" and "))),
        };

        Some(Permitted { shape, need })
    };
    let mut permitted: Vec<_> = shapes.into_iter().filter_map(of).collect();
    permitted.sort_by_key(|kind| kind.need.is_some());

    permitted
}

pub fn table() -> String {
    let lines = ROWS.iter().map(|row| {
        let class = match row.class {
            Certain => "certain".to_string(),
            Possible(need) => format!("possible, needs {need}"),
            Impossible => "impossible".into(),
        };
        let proof = match row.proof {
            History(names) => format!("history `{}`", names.join("`, `")),
            Source(text) => text.into(),
        };

        format!("| {} | {} | {} | {class} | {proof} |\n", operation(row.operation), shown(row.shape), row.options)
    });

    ["| Operation | Class of the cause | Options | The kind is | Proof |\n|---|---|---|---|---|\n".into()].into_iter().chain(lines).collect()
}

fn operation(operation: Operation) -> &'static str {
    match operation {
        Activity => "Activity",
        Local => "Local activity",
        Child => "Child workflow",
        Nexus => "Nexus operation",
        External => "Signal or cancellation to another workflow",
    }
}

fn shown(shape: Shape) -> String {
    match shape {
        Application(non_retryable) => format!("`ApplicationFailure`, `isNonRetryable()` is `{non_retryable}`"),
        Timeout(number) => format!("`TimeoutFailure`, type {number}"),
        Plain(class) => format!("`{class}`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::decoded;
    use serde_json::Value;
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    const FAILURES: &str = "Temporal\\Exception\\Failure\\";

    fn histories() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/histories/failures")
    }

    fn proofs() -> Vec<(&'static Row, &'static str)> {
        let names = |row: &'static Row| match row.proof {
            History(names) => names,
            Source(_) => &[],
        };

        ROWS.iter().flat_map(|row| names(row).iter().map(move |name| (row, *name))).collect()
    }

    fn payloads(event: &Value, attributes: &str, field: &str) -> Vec<Value> {
        decoded(&event[attributes][field], 1, attributes).unwrap()
    }

    fn limits(operation: Operation, input: &[Value]) -> Limits {
        let mut limits = Limits { operation, ..Limits::default() };
        let timeouts = match operation {
            Activity | Local => input.get(1),
            Nexus => input.get(3),
            Child | External => None,
        };
        for (name, seconds) in timeouts.and_then(Value::as_object).into_iter().flatten() {
            limits.set(name, seconds.as_i64().map(|seconds| i128::from(seconds) * 1000));
        }
        if operation == Child {
            for (name, index) in [("WorkflowRun", 2), ("WorkflowExecution", 6)] {
                limits.set(name, input.get(index).map_or(Some(0), |seconds| seconds.as_i64().map(i128::from)));
            }
        } else if operation != Nexus {
            limits.attempts = Attempts::of(Some(input.get(2).and_then(Value::as_i64)));
        }

        limits
    }

    fn shape(operation: Operation, result: &Value) -> Shape {
        let failure = if operation == Local { result } else { &result["previous"] };
        let class = failure["class"].as_str().unwrap();
        let class = class.strip_prefix(FAILURES).unwrap_or("HandlerException");
        match class {
            "ApplicationFailure" => Application(failure["isNonRetryable"].as_bool().unwrap()),
            "TimeoutFailure" => Timeout(failure["timeoutType"].as_i64().unwrap()),
            _ => ROWS.iter().map(|row| row.shape).find(|shape| matches!(shape, Plain(known) if *known == class)).unwrap(),
        }
    }

    fn observed(operation: Operation, name: &str) -> (Limits, Shape) {
        let text = fs::read_to_string(histories().join(format!("{name}.json"))).unwrap();
        let history: Value = serde_json::from_str(&text).unwrap();
        let events = history["events"].as_array().unwrap();
        let input = payloads(&events[0], "workflowExecutionStartedEventAttributes", "input");
        let result = payloads(events.last().unwrap(), "workflowExecutionCompletedEventAttributes", "result").remove(0);

        (limits(operation, &input), shape(operation, &result))
    }

    #[test]
    fn row_applies_to_the_options_of_its_history() {
        for (row, name) in proofs() {
            let (limits, _) = observed(row.operation, name);
            let first = ROWS.iter().position(|other| other.operation == row.operation && other.shape == row.shape && (other.applies)(&limits));

            assert_eq!(first.map(|index| ROWS[index].options), Some(row.options), "{name}");
        }
    }

    #[test]
    fn history_shows_the_kind_of_its_row() {
        for (row, name) in proofs() {
            let (_, shape) = observed(row.operation, name);

            assert_eq!(shape == row.shape, row.class != Impossible, "{name}");
        }
    }

    #[test]
    fn table_names_each_history() {
        let named: BTreeSet<_> = proofs().into_iter().map(|(_, name)| format!("{name}.json")).collect();
        let kept: BTreeSet<_> = fs::read_dir(histories()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();

        assert_eq!(named, kept);
    }
}
