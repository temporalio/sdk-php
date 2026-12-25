use super::lint;

#[test]
fn a_clock_in_a_registered_signal_is_found() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerSignal('add', function () {\ntime(); }); yield Workflow::timer(1); } }";

    assert_eq!(lint("registered-signal", members), ["3: wall clock time()"]);
}

#[test]
fn a_clock_in_a_registered_signal_with_a_calculated_name_is_found() {
    let members = "#[WorkflowMethod] function run(string $name) { Workflow::registerSignal($name, function () {\ntime(); }); yield Workflow::timer(1); } }";

    assert_eq!(lint("registered-name", members), ["3: wall clock time()"]);
}

#[test]
fn a_clock_in_the_validator_of_a_registered_update_is_found() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerUpdate('add', function () {}, function () {\ntime(); }); yield Workflow::timer(1); } }";

    assert_eq!(lint("registered-validator", members), ["3: wall clock time()"]);
}
