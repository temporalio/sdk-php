use super::given::{Case, check_classes};

#[test]
fn the_steps_of_an_own_function_are_steps_of_the_workflow() {
    check_classes(&[
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield from $this->work(); }
    private function work() { $this->checks->inspect(); yield Workflow::timer(5); }
",
            answer: "lost",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->work(); }
    private function work() { yield $this->checks->inspect(); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->work(); }
    private function work() { return $this->checks->inspect(); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { $this->work(); yield Workflow::timer(5); }
    private function work() { return $this->checks->inspect(); }
",
            answer: "lost",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->finish($this->checks->inspect()); }
    private function finish($job) { yield $job; }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield $this->finish(fn() => $this->checks->inspect()); }
    private function finish(callable $job) { yield $job(); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { $job = $this->checks->inspect(); yield (function () use ($job) { yield $job; })(); }
",
            answer: "green",
        },
    ]);
}

#[test]
fn the_steps_of_a_different_class_are_steps_of_the_workflow() {
    check_classes(&[
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield from (new Wait())->finish($this->checks->inspect()); }
",
            answer: "green",
        },
        Case {
            code: "
    #[WorkflowMethod]
    public function run() { yield from (new Leave())->finish($this->checks->inspect()); }
",
            answer: "lost",
        },
        Case {
            code: "
    private Work $work;
    #[WorkflowMethod]
    public function run() { yield from $this->work->finish($this->checks->inspect()); }
",
            answer: "maybe lost",
        },
    ]);
}

#[test]
fn a_function_that_calls_itself_is_not_known() {
    check_classes(&[Case {
        code: "
    #[WorkflowMethod]
    public function run() { yield from $this->work(3); }
    private function work(int $left) { yield $this->checks->inspect(); yield from $this->work($left - 1); }
",
        answer: "the function calls itself",
    }]);
}

#[test]
fn a_step_of_a_value_without_a_type_is_not_known() {
    check_classes(&[Case {
        code: "
    private $desk;
    #[WorkflowMethod]
    public function run() { yield $this->desk->inspect(); }
",
        answer: "the target of the call is not known, and it can be a step, the value comes from code that is not known",
    }]);
}

#[test]
fn a_step_of_a_function_that_is_absent_is_not_known() {
    check_classes(&[Case {
        code: "
    #[WorkflowMethod]
    public function run() { $this->desk()->inspect(); yield Workflow::timer(5); }
",
        answer: "the target of the call is not known, and it can be a step",
    }]);
}
