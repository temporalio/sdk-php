use super::lint;

#[test]
fn a_property_that_the_closure_writes_is_found() {
    let members = "private $seat; #[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nreturn $this->seat = random_int(1, 9); }); return $this->seat; } }";

    assert_eq!(lint("side-state-property", members), ["3: state in a side effect $this->seat"]);
}

#[test]
fn a_property_that_a_method_writes_for_the_closure_is_found() {
    let members = "private $seat; #[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => $this->take()); return $this->seat; }\nprivate function take() { $this->seat = random_int(1, 9); } }";

    assert_eq!(lint("side-state-method", members), ["3: state in a side effect $this->seat"]);
}

#[test]
fn an_object_that_another_class_changes_in_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { $hall = new Hall(); yield Workflow::sideEffect(fn () => $hall->take()); return $hall->seat; } }\nclass Hall { public $seat; function take() { $this->seat = random_int(1, 9); } }";

    assert_eq!(lint("side-state-class", members), ["3: state in a side effect $this->seat"]);
}

#[test]
fn a_write_in_a_closure_in_a_variable_is_found() {
    let members = "private $seat; #[WorkflowMethod] function run() { $take = function () {\n$this->seat = random_int(1, 9); }; yield Workflow::sideEffect($take); return $this->seat; } }";

    assert_eq!(lint("side-state-variable", members), ["3: state in a side effect $this->seat"]);
}

#[test]
fn a_captured_reference_that_the_closure_writes_is_found() {
    let members = "#[WorkflowMethod] function run() { $shard = 0; yield Workflow::sideEffect(function () use (&$shard) {\n$shard = random_int(1, 9); }); return $shard; } }";

    assert_eq!(lint("side-state-reference", members), ["3: state in a side effect $shard"]);
}

#[test]
fn a_static_property_that_the_closure_writes_is_found() {
    let members = "private static $seat; #[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nself::$seat = random_int(1, 9); }); return self::$seat; } }";

    assert_eq!(lint("side-state-static", members), ["3: state in a side effect Greetings\\Flow\\Flow::$seat"]);
}

#[test]
fn a_queue_that_the_closure_changes_is_found() {
    let members = "#[WorkflowMethod] function run() { $queue = new \\SplQueue(); $queue->enqueue(1); yield Workflow::sideEffect(function () use ($queue) {\nreturn $queue->dequeue(); }); return count($queue); } }";

    assert_eq!(lint("side-state-queue", members), ["3: state in a side effect SplQueue::dequeue()"]);
}

#[test]
fn an_object_that_can_be_new_or_shared_is_possible() {
    let members = "private $hall; #[WorkflowMethod] function run(bool $new) { $this->hall = new Hall(); yield Workflow::sideEffect(function () use ($new) { $hall = $new ? new Hall() : $this->hall;\n$hall->seat = random_int(1, 9); }); return $this->hall->seat; } } class Hall { public $seat; }";

    assert_eq!(lint("side-state-either", members), ["3: state in a side effect $hall->seat through an object that is not known"]);
}

#[test]
fn data_that_the_closure_makes_itself_is_permitted() {
    let members = "#[WorkflowMethod] function run() { return yield Workflow::sideEffect(function () { $hall = new Hall(); $hall->seat = random_int(1, 9); $all = [1]; $all[] = $hall->seat; return $all; }); } } class Hall { public $seat; }";

    assert_eq!(lint("side-state-own", members), [""; 0]);
}

#[test]
fn a_new_object_of_a_class_that_other_code_changes_too_is_permitted() {
    let members = "public $hall; #[WorkflowMethod] function run() { $this->hall = new Hall(); $this->hall->add(1); $this->hall = yield Workflow::sideEffect(fn () => $this->hall->mixed()); return $this->hall; } } class Hall { public $seats = []; function add(int $seat) { $this->seats[] = $seat; } function mixed() { $new = new self(); foreach ($this->seats as $seat) { $new->add(random_int(1, 9)); } return $new; } }";

    assert_eq!(lint("side-state-new", members), [""; 0]);
}

#[test]
fn a_captured_value_that_the_closure_writes_is_permitted() {
    let members = "#[WorkflowMethod] function run() { $shard = 0; $shard = yield Workflow::sideEffect(function () use ($shard) { $shard = random_int(1, 9); return $shard; }); return $shard; } }";

    assert_eq!(lint("side-state-value", members), [""; 0]);
}

#[test]
fn a_result_that_the_workflow_writes_is_permitted() {
    let members =
        "private $seat; #[WorkflowMethod] function run() { $this->seat = yield Workflow::sideEffect(fn () => random_int(1, 9)); return $this->seat; } }";

    assert_eq!(lint("side-state-result", members), [""; 0]);
}

#[test]
fn a_property_that_nobody_reads_outside_the_closure_is_a_cache() {
    let members = "private $names; #[WorkflowMethod] function run() { return yield Workflow::sideEffect(function () { $this->names ??= ['a', 'b']; return $this->names[random_int(0, 1)]; }); } }";

    assert_eq!(lint("side-state-cache", members), [""; 0]);
}
