use super::kit::with_flow;
use super::{HEAD, lint, messages};

const LOCK: &str = "The workflow does not wait for the lock, so the code after this line runs while another call holds the lock. Write yield before it.";

fn run(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run(array $all) {{ $mutex = new Mutex();\n{body} yield Workflow::timer(1); }} }}"))
}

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

#[test]
fn a_lock_that_nobody_waits_for_is_dropped() {
    let body = "$mutex = new Mutex(); $mutex->lock(); yield Workflow::timer(1); $mutex->unlock();";
    let flow = with_flow("lint-dropped-lock-message", &format!("{HEAD}#[WorkflowMethod] function run() {{ {body} }} }}"));

    assert_eq!(run("dropped-lock", "$mutex->lock();"), ["3: dropped promise Temporal\\Workflow\\Mutex::lock()"]);
    assert_eq!(messages(&flow), [LOCK]);
}

#[test]
fn a_lock_that_a_method_returns_is_dropped_by_its_caller() {
    let members =
        "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$this->take(new Mutex()); } private function take($mutex) { return $mutex->lock(); } }";

    assert_eq!(lint("dropped-lock-method", members), ["3: dropped promise Greetings\\Flow\\Flow::take()"]);
}

#[test]
fn a_lock_that_the_code_waits_for_is_used() {
    assert_eq!(run("used-lock", "yield $mutex->lock(); $taken = $mutex->lock(); yield $taken; if ($mutex->tryLock()) { $mutex->unlock(); }"), [""; 0]);
}

#[test]
fn a_wait_for_all_promises_of_a_list_is_dropped() {
    let body = "Promise::all($all);\nPromise::any($all);\nPromise::race($all);\nPromise::some($all, 2);\n\\React\\Promise\\all($all);";
    let found = [
        "3: dropped promise Temporal\\Promise::all()",
        "4: dropped promise Temporal\\Promise::any()",
        "5: dropped promise Temporal\\Promise::race()",
        "6: dropped promise Temporal\\Promise::some()",
        "7: dropped promise React\\Promise\\all()",
    ];

    assert_eq!(run("dropped-all", body), found);
}

#[test]
fn a_callback_of_a_promise_needs_no_wait() {
    let body = "Promise::map($all, fn ($one) => $one); Workflow::timer(1)->then(fn () => 1); Promise::all($all)->then(fn () => 1); Promise::resolve(1);";

    assert_eq!(run("used-callback", body), [""; 0]);
}

#[test]
fn the_start_of_a_child_that_nobody_waits_for_is_dropped() {
    let body = "$child = Workflow::newUntypedChildWorkflowStub('send'); $sent = $child->start();\n$child->getExecution(); yield $sent;";

    assert_eq!(run("dropped-execution", body), ["4: dropped promise Temporal\\Workflow\\ChildWorkflowStubInterface::getExecution()"]);
}

#[test]
fn a_nexus_operation_that_nobody_waits_for_is_dropped() {
    let body = "Workflow::executeNexusOperation('send');\n$desk = Workflow::newUntypedNexusServiceStub(new Workflow\\NexusOperationOptions());\n$desk->execute('send');\n$desk->start('send');";
    let found = [
        "3: dropped promise Temporal\\Workflow::executeNexusOperation()",
        "5: dropped promise Temporal\\Workflow\\NexusServiceStubInterface::execute()",
        "6: dropped promise Temporal\\Workflow\\NexusServiceStubInterface::start()",
    ];

    assert_eq!(run("dropped-nexus", body), found);
}
