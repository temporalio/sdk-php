use super::lint;

#[test]
fn a_timer_that_nobody_waits_for_is_dropped() {
    assert_eq!(lint("dropped", "#[WorkflowMethod] function run() {\n$timer = Workflow::timer(1); } }"), ["3: dropped promise Temporal\\Workflow::timer()"]);
}

#[test]
fn a_promise_in_an_array_that_the_code_waits_for_is_used() {
    let members = "#[WorkflowMethod] function run() { $all = []; $all[] = Workflow::timer(1); yield Promise::all($all); } }";

    assert_eq!(lint("used-array", members), [""; 0]);
}

#[test]
fn a_promise_that_compact_reads_is_used() {
    let members = "#[WorkflowMethod] function run() { $timer = Workflow::timer(1); yield Promise::all(compact('timer')); } }";

    assert_eq!(lint("used-compact", members), [""; 0]);
}

#[test]
fn a_promise_in_a_reference_is_used() {
    let members =
        "#[WorkflowMethod] function run() { $all = []; $add = function () use (&$all) { $all[] = Workflow::timer(1); }; $add(); yield Promise::all($all); } }";

    assert_eq!(lint("used-reference", members), [""; 0]);
}
