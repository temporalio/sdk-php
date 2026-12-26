use super::given::{Case, check_classes};

const ENDS: &str = "handler";

#[test]
fn a_handler_runs_when_the_workflow_ends() {
    check_classes(&[
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->checks->inspect(); }
    #[UpdateMethod]
    public function accept() { yield $this->checks->note(); }
",
            answer: ENDS,
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->checks->inspect(); }
    #[SignalMethod]
    public function accept() { yield $this->checks->note(); }
",
            answer: ENDS,
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield $this->checks->inspect();
        } finally {
            yield Workflow::await(fn() => Workflow::allHandlersFinished());
        }
    }
    #[UpdateMethod]
    public function accept() { yield $this->checks->note(); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run()
    {
        yield $this->checks->inspect();
        yield Workflow::await(Workflow::allHandlersFinished(...));
    }
    #[UpdateMethod]
    public function accept() { yield $this->checks->note(); }
",
            answer: ENDS,
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->checks->inspect(); }
    #[UpdateMethod(unfinishedPolicy: HandlerUnfinishedPolicy::Abandon)]
    public function accept() { yield $this->checks->note(); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->checks->inspect(); }
    #[UpdateMethod]
    public function accept() { $this->answer = 'yes'; }
",
            answer: "green",
        },
    ]);
}

#[test]
fn a_workflow_waits_for_the_value_of_a_handler() {
    check_classes(&[
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield Workflow::await(fn() => $this->answer !== null); }
    #[UpdateMethod]
    public function accept() { $this->answer = 'yes'; yield $this->checks->note(); }
",
            answer: ENDS,
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield Workflow::await(fn() => $this->isAnswered()); }
    #[UpdateMethod]
    public function accept() { $this->answer = 'yes'; yield $this->checks->note(); }
    private function isAnswered(): bool { return $this->answer !== null; }
",
            answer: ENDS,
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield Workflow::await(fn() => $this->answer !== null); }
    #[UpdateMethod]
    public function accept() { yield $this->checks->note(); $this->answer = 'yes'; }
",
            answer: "maybe handler",
        },
    ]);
}

#[test]
fn a_handler_that_the_code_registers_is_not_known() {
    check_classes(&[
        Case {
            code: "
    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerSignal('accept', function () { yield $this->checks->note(); });
        yield $this->checks->inspect();
    }
",
            answer: "the code registers a handler with steps",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerSignal('accept', function () { $this->answer = 'yes'; });
        yield $this->checks->inspect();
    }
",
            answer: "green",
        },
    ]);
}
