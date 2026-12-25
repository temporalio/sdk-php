use super::lint;

const SIGNAL: &str = "private bool $isDone = false; #[SignalMethod] function end() { $this->isDone = true; }\n";

#[test]
fn a_write_after_a_wait_erases_a_signal() {
    let run = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$this->isDone = false;\nyield Workflow::await(fn () => $this->isDone); } }";

    assert_eq!(lint("lost", &format!("{SIGNAL}{run}")), ["4: lost message $this->isDone before the wait"]);
}

#[test]
fn a_write_before_the_first_wait_erases_nothing() {
    let run = "#[WorkflowMethod] function run() { $this->isDone = false; yield Workflow::await(fn () => $this->isDone); } }";

    assert_eq!(lint("not-lost", &format!("{SIGNAL}{run}")), [""; 0]);
}
