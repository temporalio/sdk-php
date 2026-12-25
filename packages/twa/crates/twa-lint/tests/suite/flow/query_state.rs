use super::lint;

#[test]
fn a_count_that_the_workflow_reads_is_found() {
    let members = "private $views = 0; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->views; }\n#[Workflow\\QueryMethod] function read() { return $this->views++; } }";

    assert_eq!(lint("query-state-count", members), ["3: state in a query $this->views"]);
}

#[test]
fn a_write_in_a_method_that_the_query_calls_is_found() {
    let members = "private $seen; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->seen; } #[Workflow\\QueryMethod] function read() { $this->mark(); return 1; }\nprivate function mark() { $this->seen = true; } }";

    assert_eq!(lint("query-state-method", members), ["3: state in a query $this->seen"]);
}

#[test]
fn a_write_in_another_class_that_the_query_calls_is_found() {
    let members = "private $tour; #[WorkflowMethod] function run() { $this->tour = new Tour(); yield Workflow::timer(1); return $this->tour->stop; } #[Workflow\\QueryMethod] function read() { return $this->tour->next(); } }\nclass Tour { public $stop = 0; function next() { return $this->stop = 5; } }";

    assert_eq!(lint("query-state-class", members), ["3: state in a query $this->stop"]);
}

#[test]
fn a_queue_that_the_query_changes_is_found() {
    let members = "private $stops; #[WorkflowMethod] function run() { $this->stops = new \\SplQueue(); $this->stops->enqueue('a'); yield Workflow::timer(1); return $this->stops->dequeue(); }\n#[Workflow\\QueryMethod] function next() { return $this->stops->dequeue(); } }";

    assert_eq!(lint("query-state-queue", members), ["3: state in a query SplQueue::dequeue()"]);
}

#[test]
fn a_registered_query_that_writes_is_found() {
    let members = "private $target = 20; #[WorkflowMethod] function run() { Workflow::registerQuery('target', function () {\n$this->target = 21; return $this->target; }); yield Workflow::timer(1); return $this->target; } }";

    assert_eq!(lint("query-state-registered", members), ["3: state in a query $this->target"]);
}

#[test]
fn a_registered_query_in_a_variable_that_writes_a_reference_is_found() {
    let members = "#[WorkflowMethod] function run() { $target = 20; $read = function () use (&$target) {\nreturn $target = 21; }; Workflow::registerQuery('target', $read); yield Workflow::timer(1); return $target; } }";

    assert_eq!(lint("query-state-variable", members), ["3: state in a query $target"]);
}

#[test]
fn a_registered_query_with_a_calculated_name_that_writes_is_found() {
    let members = "private $target = 20; #[WorkflowMethod] function run(string $name) { Workflow::registerQuery($name, function () {\n$this->target = 21; }); yield Workflow::timer(1); return $this->target; } }";

    assert_eq!(lint("query-state-calculated", members), ["3: state in a query $this->target"]);
}

#[test]
fn a_count_that_only_the_query_reads_is_possible() {
    let members = "private $views = 0; #[WorkflowMethod] function run() { yield Workflow::timer(1); }\n#[Workflow\\QueryMethod] function read() { return ++$this->views; } }";

    assert_eq!(lint("query-state-own-count", members), ["3: state in a query $this->views through data that only this code reads"]);
}

#[test]
fn a_lock_of_the_sdk_that_the_query_takes_is_found() {
    let members = "private $lock; function __construct() { $this->lock = new Workflow\\Mutex(); } #[WorkflowMethod] function run() { yield $this->lock->lock(); $this->lock->unlock(); } #[Workflow\\QueryMethod] function read() {\nreturn $this->lock->tryLock(); } }";

    assert_eq!(lint("query-state-lock", members), ["3: state in a query Temporal\\Workflow\\Mutex::tryLock()"]);
}

#[test]
fn a_look_at_a_lock_of_the_sdk_is_permitted() {
    let members = "private $lock; function __construct() { $this->lock = new Workflow\\Mutex(); } #[WorkflowMethod] function run() { yield $this->lock->lock(); $this->lock->unlock(); } #[Workflow\\QueryMethod] function read() { return $this->lock->isLocked(); } }";

    assert_eq!(lint("query-state-lock-look", members), [""; 0]);
}

#[test]
fn the_details_of_the_run_that_the_query_writes_are_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); } #[Workflow\\QueryMethod] function read() {\nWorkflow::setCurrentDetails('read'); return Workflow::getCurrentDetails(); } }";

    assert_eq!(lint("query-state-details", members), ["3: state in a query Temporal\\Workflow::setCurrentDetails()"]);
}

#[test]
fn a_list_that_the_query_makes_again_and_that_only_it_reads_is_permitted() {
    let members = "private $stops = []; private $index = null; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() { if ($this->index === null) { $this->index = []; foreach ($this->stops as $stop) { $this->index[$stop][] = $stop; } } return $this->index; } }";

    assert_eq!(lint("query-state-index", members), [""; 0]);
}

#[test]
fn a_list_that_the_query_makes_again_only_at_times_is_possible() {
    let members = "private $names = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); } #[Workflow\\QueryMethod] function read(string $name, bool $new) { if ($new) { $this->names = []; }\n$this->names[] = $name; return $this->names; } }";

    assert_eq!(
        lint("query-state-index-part", members),
        ["2: state in a query $this->names through data that only this code reads", "3: state in a query $this->names through data that only this code reads"]
    );
}

#[test]
fn a_reference_to_a_property_that_the_query_writes_is_found() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() { foreach ($this->stops as &$stop) {\n$stop = strtoupper($stop); } return $this->stops; } }";

    assert_eq!(lint("query-state-reference", members), ["3: state in a query $stop"]);
}

#[test]
fn a_property_that_a_method_gets_as_a_reference_is_found() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[Workflow\\QueryMethod] function read() { $this->fill($this->stops); return $this->stops; }\nprivate function fill(array &$stops) { $stops[] = 1; } }";

    assert_eq!(lint("query-state-argument", members), ["3: state in a query $stops"]);
}

#[test]
fn a_property_that_the_query_sorts_is_found() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() {\nsort($this->stops); return $this->stops; } }";

    assert_eq!(lint("query-state-sort", members), ["3: state in a query $this->stops"]);
}

#[test]
fn the_last_item_of_a_list_is_permitted() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() { return [reset($this->stops), end($this->stops)]; } }";

    assert_eq!(lint("query-state-end", members), [""; 0]);
}

#[test]
fn a_position_that_the_workflow_reads_is_found() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); return current($this->stops); } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() {\nreturn next($this->stops); } }";

    assert_eq!(lint("query-state-position", members), ["3: state in a query $this->stops"]);
}

#[test]
fn a_reference_to_a_cache_is_permitted() {
    let members = "private $texts = []; #[WorkflowMethod] function run() { yield Workflow::timer(1); } #[Workflow\\QueryMethod] function read(string $key) { $text = &$this->texts[$key]; if ($text === null) { $text = strtoupper($key); } return $text; } }";

    assert_eq!(lint("query-state-cache-reference", members), [""; 0]);
}

#[test]
fn unknown_code_that_gets_the_workflow_does_not_call_its_methods() {
    let members = "private $stops = []; private $mapper; function __construct() { $this->mapper = new \\Acme\\Mapper(); } #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[SignalMethod] function add($stop) { $this->stops[] = $stop; } #[Workflow\\QueryMethod] function read() { return $this->mapper->map($this); } }";

    assert_eq!(lint("query-state-unknown", members), [""; 0]);
}

#[test]
fn unknown_code_that_gets_a_closure_can_call_it() {
    let members = "private $stops = []; private $all; function __construct() { $this->all = new \\Acme\\Collection(); } #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[Workflow\\QueryMethod] function read() { $this->all->each(function ($stop) {\n$this->stops[] = $stop; }); } }";

    assert_eq!(lint("query-state-callback", members), ["3: state in a query $this->stops through the method each of an object that is not known"]);
}

#[test]
fn a_cache_that_the_workflow_does_not_read_is_permitted() {
    let members = "private $text; private $stops = [1, 2]; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->stops; } #[Workflow\\QueryMethod] function read() { return $this->text ??= implode(', ', $this->stops); } }";

    assert_eq!(lint("query-state-cache", members), [""; 0]);
}

#[test]
fn a_query_that_only_reads_is_permitted() {
    let members = "private $stops = []; #[WorkflowMethod] function run() { $this->stops[] = 1; yield Workflow::timer(1); return $this->stops; } #[Workflow\\QueryMethod] function read() { $stops = $this->stops; $stops[] = 2; sort($stops); return $stops; } }";

    assert_eq!(lint("query-state-reads", members), [""; 0]);
}

#[test]
fn a_clone_that_the_query_changes_is_permitted() {
    let members = "private $stops; #[WorkflowMethod] function run() { $this->stops = new \\SplQueue(); yield Workflow::timer(1); return $this->stops->dequeue(); } #[Workflow\\QueryMethod] function next() { $stops = clone $this->stops; return $stops->dequeue(); } }";

    assert_eq!(lint("query-state-clone", members), [""; 0]);
}

#[test]
fn a_copy_with_its_own_parts_that_the_query_changes_is_permitted() {
    let members = "private Tour $tour; function __construct() { $this->tour = new Tour(); } #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->tour->next(); } #[Workflow\\QueryMethod] function read() { $tour = clone $this->tour; return $tour->next(); } } class Tour { private \\SplQueue $stops; function __construct() { $this->stops = new \\SplQueue(); } function __clone() { $this->stops = clone $this->stops; } function next() { return $this->stops->dequeue(); } }";

    assert_eq!(lint("query-state-parts", members), [""; 0]);
}

#[test]
fn a_copy_that_shares_its_parts_is_found() {
    let members = "private Tour $tour; function __construct() { $this->tour = new Tour(); } #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->tour->next(); } #[Workflow\\QueryMethod] function read() { $tour = clone $this->tour; return $tour->next(); } } class Tour { private \\SplQueue $stops; function __construct() { $this->stops = new \\SplQueue(); }\nfunction next() { return $this->stops->dequeue(); } }";

    assert_eq!(lint("query-state-shared-parts", members), ["3: state in a query SplQueue::dequeue()"]);
}

#[test]
fn a_signal_that_writes_is_permitted() {
    let members = "private $target = 20; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->target; } #[SignalMethod] function change(int $target) { $this->target = $target; } }";

    assert_eq!(lint("query-state-signal", members), [""; 0]);
}
