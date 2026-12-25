use super::lint;

const SIGNAL: &str = "private bool $isPaid = false; #[SignalMethod] function pay() { $this->isPaid = true; }\n";

#[test]
fn a_write_after_a_wait_erases_a_signal() {
    let run = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$this->isPaid = false;\nyield Workflow::await(fn () => $this->isPaid); } }";

    assert_eq!(lint("lost", &format!("{SIGNAL}{run}")), ["4: lost message $this->isPaid before the wait"]);
}

#[test]
fn a_write_before_the_first_wait_erases_nothing() {
    let run = "#[WorkflowMethod] function run() { $this->isPaid = false; yield Workflow::await(fn () => $this->isPaid); } }";

    assert_eq!(lint("not-lost", &format!("{SIGNAL}{run}")), [""; 0]);
}
