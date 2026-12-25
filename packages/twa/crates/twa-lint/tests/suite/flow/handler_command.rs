use super::lint;

#[test]
fn a_timer_in_a_query_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); }\n#[Workflow\\QueryMethod] function read() { return Workflow::timer(2); } }";

    assert_eq!(lint("handler-command-query", members), ["3: command in a query or a validator Temporal\\Workflow::timer()"]);
}

#[test]
fn a_saga_that_the_query_starts_is_found() {
    let members = "private $saga; function __construct() { $this->saga = new Workflow\\Saga(); } #[WorkflowMethod] function run() { $this->saga->addCompensation(fn () => 1); yield Workflow::timer(1); } #[Workflow\\QueryMethod] function read() {\n$this->saga->compensate(); } }";

    assert_eq!(lint("handler-command-saga", members), ["3: command in a query or a validator Temporal\\Workflow\\Saga::compensate()"]);
}

#[test]
fn a_yield_in_a_query_is_found() {
    let members = "private $ready; #[WorkflowMethod] function run() { yield Workflow::timer(1); }\n#[Workflow\\QueryMethod] function read() { yield 1; return $this->ready; } }";

    assert_eq!(lint("handler-command-yield", members), ["3: command in a query or a validator yield"]);
}

#[test]
fn a_wait_in_a_query_is_found() {
    let members = "private $ready; #[WorkflowMethod] function run() { yield Workflow::timer(1); }\n#[Workflow\\QueryMethod] function read() { yield Workflow::await(fn () => $this->ready); return $this->ready; } }";

    assert_eq!(lint("handler-command-await", members), ["3: command in a query or a validator Temporal\\Workflow::await()"]);
}

#[test]
fn a_memo_that_a_method_writes_for_a_validator_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); } #[UpdateMethod] function change(string $slot) { return $slot; } #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(string $slot) { $this->keep($slot); }\nprivate function keep(string $slot) { Workflow::upsertMemo(['slot' => $slot]); } }";

    assert_eq!(lint("handler-command-validator", members), ["3: command in a query or a validator Temporal\\Workflow::upsertMemo()"]);
}

#[test]
fn an_activity_that_another_class_starts_for_a_query_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); } #[Workflow\\QueryMethod] function read() { return (new Slots())->read(); } }\nclass Slots { function read() { return Workflow::executeActivity('read'); } }";

    assert_eq!(lint("handler-command-class", members), ["3: command in a query or a validator Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_command_in_a_registered_query_in_a_variable_is_found() {
    let members = "#[WorkflowMethod] function run() { $read = function () {\nreturn Workflow::executeActivity('read'); }; Workflow::registerQuery('read', $read); yield Workflow::timer(1); } }";

    assert_eq!(lint("handler-command-variable", members), ["3: command in a query or a validator Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_command_in_a_registered_validator_is_found() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerUpdate('change', fn (string $slot) => $slot, function (string $slot) {\nWorkflow::upsertMemo(['slot' => $slot]); }); yield Workflow::timer(1); } }";

    assert_eq!(lint("handler-command-registered", members), ["3: command in a query or a validator Temporal\\Workflow::upsertMemo()"]);
}

#[test]
fn a_command_in_a_signal_and_in_an_update_is_permitted() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); } #[SignalMethod] function add() { yield Workflow::timer(1); } #[UpdateMethod] function change(string $slot) { Workflow::upsertMemo(['slot' => $slot]); return yield Workflow::executeActivity('change'); } }";

    assert_eq!(lint("handler-command-other", members), [""; 0]);
}

#[test]
fn a_query_that_reads_the_data_of_the_workflow_is_permitted() {
    let members = "private $slot; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->slot; } #[Workflow\\QueryMethod] function read() { return [$this->slot, Workflow::getInfo()->attempt, Workflow::now()->format('c')]; } }";

    assert_eq!(lint("handler-command-reads", members), [""; 0]);
}
