use twa::temporal::go::{VARIABLES, does_not_run, is_clean, is_closed};
use twa::temporal::go::{infection, reason_not_known, rows};

const CLEAN_IN_WORKFLOWCHECK: [&str; 13] = [
    "(reflect.Value).Interface",
    "(*internal/godebug.Setting).Value",
    "fmt.Append",
    "fmt.Appendf",
    "fmt.Appendln",
    "fmt.Errorf",
    "fmt.Sprintf",
    "fmt.Sprint",
    "fmt.Sprintln",
    "fmt.Sscan",
    "fmt.Sscanf",
    "fmt.Sscanln",
    "(error).Error",
];

fn those<'a>(names: &[&'a str], has: fn(&str) -> bool) -> Vec<&'a str> {
    names.iter().copied().filter(|name| has(name)).collect()
}

#[test]
fn the_packages_of_the_sdk_are_closed() {
    let packages = [
        "go.temporal.io/sdk/workflow",
        "go.temporal.io/sdk/internal",
        "go.temporal.io/sdk/internal/common/metrics",
        "go.temporal.io/sdk/converter",
        "go.temporal.io/sdk/log",
        "runtime",
    ];
    assert_eq!(those(&packages, is_closed), packages);
}

#[test]
fn the_other_packages_are_open() {
    let packages = [
        "go.temporal.io/sdk/contrib/opentelemetry",
        "go.temporal.io/api/common/v1",
        "runtime/debug",
        "time",
        "example.com/news/app",
    ];
    assert_eq!(those(&packages, is_closed), [""; 0]);
}

#[test]
fn a_function_that_workflowcheck_trusts_is_clean() {
    assert_eq!(
        those(&CLEAN_IN_WORKFLOWCHECK, is_clean),
        CLEAN_IN_WORKFLOWCHECK
    );
}

#[test]
fn a_function_that_sorts_the_keys_of_a_map_is_clean() {
    assert!(is_clean("encoding/json.Marshal"));
    assert!(is_clean("(net/url.Values).Encode"));
}

#[test]
fn a_function_that_keeps_the_order_of_a_map_is_not_clean() {
    let names = ["maps.Keys", "maps.Values", "encoding/json/v2.Marshal"];
    assert_eq!(those(&names, is_clean), [""; 0]);
}

#[test]
fn a_side_effect_and_an_activity_do_not_run_their_function_in_the_workflow() {
    let names = [
        "go.temporal.io/sdk/workflow.SideEffect",
        "go.temporal.io/sdk/workflow.SideEffectWithOptions",
        "go.temporal.io/sdk/workflow.MutableSideEffect",
        "go.temporal.io/sdk/workflow.MutableSideEffectWithOptions",
        "go.temporal.io/sdk/workflow.ExecuteActivity",
        "go.temporal.io/sdk/workflow.ExecuteLocalActivity",
        "go.temporal.io/sdk/workflow.ExecuteChildWorkflow",
    ];
    assert_eq!(those(&names, does_not_run), names);
}

#[test]
fn a_coroutine_and_a_condition_run_in_the_workflow() {
    let names = [
        "go.temporal.io/sdk/workflow.Go",
        "go.temporal.io/sdk/workflow.Await",
        "go.temporal.io/sdk/workflow.SetQueryHandler",
        "(go.temporal.io/sdk/internal.Selector).AddFuture",
    ];
    assert_eq!(those(&names, does_not_run), [""; 0]);
}

#[test]
fn each_counted_variable_is_infected() {
    let is_infected = |name: &str| infection(name).is_some();
    assert_eq!(those(&VARIABLES, is_infected), VARIABLES);
}

#[test]
fn a_question_about_the_replay_is_not_known() {
    assert_eq!(
        reason_not_known("go.temporal.io/sdk/workflow.IsReplaying"),
        Some("the answer is different in a replay: only a log can depend on it")
    );
    assert_eq!(reason_not_known("go.temporal.io/sdk/workflow.Now"), None);
}

#[test]
fn no_infected_function_is_clean() {
    let names = rows().flat_map(|(_, owner, row)| {
        row.names()
            .flat_map(move |name| [format!("{owner}.{name}"), format!("({owner}).{name}")])
    });
    let clean = names.filter(|name| is_clean(name));
    assert_eq!(clean.collect::<Vec<_>>(), [""; 0]);
}
