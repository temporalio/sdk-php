use super::kit::assert_verdict;
use twa_model::verdict::Verdict;

const CHILD: &str = "$child = Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()); yield $child->start();";

#[test]
fn a_child_that_a_signal_does_not_find_is_closed() {
    let body = format!("{CHILD} yield $child->signal('go'); return yield $child->getResult();");

    assert_verdict("open-signal", &body, "StandardNoOpenOperationAtTheEnd", Verdict::Holds);
}

#[test]
fn a_child_that_gets_its_signal_stays_open() {
    let body = format!("{CHILD} yield $child->signal('go'); return 1;");

    assert_verdict("open-signalled", &body, "StandardNoOpenOperationAtTheEnd", Verdict::Violated);
}
