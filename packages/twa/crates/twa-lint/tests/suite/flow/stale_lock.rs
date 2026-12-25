use super::lint;

const FIELDS: &str = "private Mutex $mutex; private int $stock = 10; private array $lines = []; function __construct() { $this->mutex = new Mutex; }
#[WorkflowMethod] function run() { yield Workflow::timer(60); return $this->stock; }\n";

#[test]
fn data_that_the_code_reads_before_the_lock_is_stale() {
    let take = "#[SignalMethod] function take(int $units) {\n$left = $this->stock - $units;\nyield $this->mutex->lock(); yield Workflow::timer(1); $this->stock = $left; $this->mutex->unlock(); } }";

    assert_eq!(lint("stale", &format!("{FIELDS}{take}")), ["5: stale lock $left before the lock"]);
}

#[test]
fn data_that_the_code_reads_after_the_lock_is_fresh() {
    let take = "#[SignalMethod] function take(int $units) { yield $this->mutex->lock(); $left = $this->stock - $units; $this->stock = $left; $this->mutex->unlock(); } }";

    assert_eq!(lint("fresh", &format!("{FIELDS}{take}")), [""; 0]);
}

#[test]
fn a_line_of_a_list_that_a_handler_fills_is_stale_in_a_locked_function() {
    let add = "#[SignalMethod] function add(string $name) { $this->lines[$name] = new \\ArrayObject([5]); }\n";
    let change = "#[UpdateMethod] function change(string $name, int $count) {\n$removed = $this->lines[$name][0] - $count;\nreturn yield Workflow::runLocked($this->mutex, function () use ($name, $count, $removed) { yield Workflow::timer($removed); $this->lines[$name] = new \\ArrayObject([$count]); }); } }";

    assert_eq!(lint("stale-line", &format!("{FIELDS}{add}{change}")), ["6: stale lock $removed before the lock"]);
}
