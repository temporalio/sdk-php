use super::lint;

#[test]
fn a_clock_in_a_side_effect_is_recorded() {
    assert_eq!(lint("side-effect", "#[WorkflowMethod] function run() { return yield Workflow::sideEffect(fn () => time()); } }"), [""; 0]);
}

#[test]
fn the_sdk_reads_a_returned_object_and_calls_none_of_its_methods() {
    let members = "#[WorkflowMethod] function run() { return new Result; } } class Result { function now() { return time(); } }";

    assert_eq!(lint("returned-object", members), [""; 0]);
}
