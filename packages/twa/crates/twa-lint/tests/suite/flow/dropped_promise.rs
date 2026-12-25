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

#[test]
fn a_promise_that_a_method_returns_is_dropped_by_its_caller() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$this->send(); } private function send() { return Workflow::executeActivity('send'); } }";

    assert_eq!(lint("dropped-method", members), ["3: dropped promise Greetings\\Flow\\Flow::send()"]);
}

#[test]
fn a_promise_that_a_method_of_a_method_returns_is_dropped_by_the_first_caller() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$this->tell(); } private function tell() { return $this->send(); } private function send() { $sent = Workflow::executeActivity('send'); return $sent; } }";

    assert_eq!(lint("dropped-method-of-method", members), ["3: dropped promise Greetings\\Flow\\Flow::tell()"]);
}

#[test]
fn a_promise_that_another_class_returns_is_dropped_by_its_caller() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n(new Mail())->send(); } } class Mail { function send() { return Workflow::executeActivity('send'); } }";

    assert_eq!(lint("dropped-class", members), ["3: dropped promise Greetings\\Flow\\Mail::send()"]);
}

#[test]
fn a_promise_that_a_closure_in_a_variable_returns_is_dropped_by_its_caller() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); $send = fn () => Workflow::executeActivity('send');\n$send(); } }";

    assert_eq!(lint("dropped-closure", members), ["3: dropped promise Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_promise_that_one_of_two_classes_returns_is_possible() {
    let members = "#[WorkflowMethod] function run(bool $quiet) { yield Workflow::timer(1); $mail = $quiet ? new Quiet() : new Mail();\n$mail->send(); } } class Mail { function send() { return Workflow::executeActivity('send'); } } class Quiet { function send() { return null; } }";

    assert_eq!(lint("dropped-either", members), ["3: dropped promise Greetings\\Flow\\Mail::send() through a method that is not known"]);
}

#[test]
fn a_promise_from_a_method_that_its_caller_waits_for_is_used() {
    let members = "#[WorkflowMethod] function run() { yield $this->send(); $all = [$this->send(), $this->send()]; yield Promise::all($all); $last = $this->send(); yield $last; } private function send() { return Workflow::executeActivity('send'); } }";

    assert_eq!(lint("used-method", members), [""; 0]);
}

#[test]
fn a_method_that_also_keeps_its_promise_is_used() {
    let members = "private $all = []; #[WorkflowMethod] function run() { $this->send(); yield Promise::all($this->all); } private function send() { return $this->all[] = Workflow::executeActivity('send'); } }";

    assert_eq!(lint("used-kept", members), [""; 0]);
}

#[test]
fn a_method_that_waits_itself_is_no_promise_that_its_caller_loses() {
    let members =
        "#[WorkflowMethod] function run() { yield from $this->send(); } private function send() { return yield Workflow::executeActivity('send'); } }";

    assert_eq!(lint("used-coroutine", members), [""; 0]);
}

#[test]
fn a_scope_that_a_method_starts_and_a_new_run_are_permitted() {
    let members = "#[WorkflowMethod] function run() { $this->start(); $this->detach(); yield Workflow::timer(1); return $this->again(); } private function start() { return Workflow::async(function () { yield Workflow::timer(1); }); } private function detach() { return Workflow::asyncDetached(function () { yield Workflow::timer(1); }); } private function again() { return Workflow::continueAsNew('Flow'); } }";

    assert_eq!(lint("used-scope", members), [""; 0]);
}

#[test]
fn a_promise_from_the_function_of_a_walk_is_dropped() {
    let members = "#[WorkflowMethod] function run(array $all) {\narray_walk($all, fn ($one) => $this->send($one)); yield Workflow::timer(1); } private function send($one) { return Workflow::executeActivity('send', [$one]); } }";

    assert_eq!(lint("dropped-walk", members), ["3: dropped promise Temporal\\Workflow::executeActivity()"]);
}

#[test]
fn a_promise_from_the_function_of_a_map_is_used() {
    let members = "#[WorkflowMethod] function run(array $all) { yield Promise::all(array_map(fn ($one) => $this->send($one), $all)); } private function send($one) { return Workflow::executeActivity('send', [$one]); } }";

    assert_eq!(lint("used-map", members), [""; 0]);
}
