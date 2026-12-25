use super::lint;

#[test]
fn a_timer_in_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nreturn Workflow::timer(1); }); } }";

    assert_eq!(lint("side-command-timer", members), ["3: command in a side effect Temporal\\Workflow::timer()"]);
}

#[test]
fn a_yield_in_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nyield 1; }); } }";

    assert_eq!(lint("side-command-yield", members), ["3: command in a side effect yield"]);
}

#[test]
fn an_awaited_timer_in_the_closure_is_found_one_time() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nyield Workflow::timer(1); }); } }";

    assert_eq!(lint("side-command-once", members), ["3: command in a side effect Temporal\\Workflow::timer()"]);
}

#[test]
fn an_activity_that_a_method_starts_for_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => $this->roll()); }\nprivate function roll() { return Workflow::executeActivity('roll'); } }";

    assert_eq!(lint("side-command-method", members), ["3: command in a side effect Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn an_activity_that_another_class_starts_for_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => (new Dice())->roll()); } }\nclass Dice { function roll() { return Workflow::executeActivity('roll'); } }";

    assert_eq!(lint("side-command-class", members), ["3: command in a side effect Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_command_in_a_closure_in_a_variable_is_found() {
    let members =
        "#[WorkflowMethod] function run() { $roll = function () {\nreturn Workflow::executeActivity('roll'); }; yield Workflow::sideEffect($roll); } }";

    assert_eq!(lint("side-command-variable", members), ["3: command in a side effect Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_wait_for_a_condition_in_the_closure_is_found() {
    let members =
        "private $ready; #[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nreturn Workflow::await(fn () => $this->ready); }); } }";

    assert_eq!(lint("side-command-await", members), ["3: command in a side effect Temporal\\Workflow::await()"]);
}

#[test]
fn a_scope_that_the_closure_starts_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nWorkflow::async(function () {}); }); } }";

    assert_eq!(lint("side-command-scope", members), ["3: command in a side effect Temporal\\Workflow::async()"]);
}

#[test]
fn a_random_number_and_a_clock_in_the_closure_are_permitted() {
    let members =
        "#[WorkflowMethod] function run() { return yield Workflow::sideEffect(fn () => [random_int(1, 6), time(), Workflow::getInfo()->attempt]); } }";

    assert_eq!(lint("side-command-none", members), [""; 0]);
}

#[test]
fn a_command_near_the_closure_is_permitted() {
    let members =
        "#[WorkflowMethod] function run() { yield Workflow::timer(1); yield Workflow::sideEffect(fn () => random_int(1, 6)); yield Workflow::timer(2); } }";

    assert_eq!(lint("side-command-near", members), [""; 0]);
}

#[test]
fn a_generator_that_the_closure_reads_itself_is_permitted() {
    let members = "#[WorkflowMethod] function run() { return yield Workflow::sideEffect(function () { foreach ($this->numbers() as $number) { $last = $number; } return $last; }); } private function numbers() { yield random_int(1, 6); } }";

    assert_eq!(lint("side-command-generator", members), [""; 0]);
}
