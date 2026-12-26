use super::given::{Case, check_steps};

#[test]
fn an_operation_that_nobody_awaits_is_lost() {
    check_steps(&[
        Case {
            code: "$this->checks->inspect(); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield $this->checks->inspect(); yield Workflow::timer(5);",
            answer: "green",
        },
        Case {
            code: "Workflow::newUntypedActivityStub()->execute('inspect'); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::newUntypedActivityStub()->execute('inspect');",
            answer: "green",
        },
        Case {
            code: "Workflow::executeActivity('inspect'); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::executeActivity('inspect');",
            answer: "green",
        },
        Case {
            code: "Workflow::executeChildWorkflow('Report'); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::executeChildWorkflow('Report');",
            answer: "green",
        },
        Case {
            code: "$this->child->run(); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield $this->child->run();",
            answer: "green",
        },
        Case {
            code: "Workflow::newUntypedChildWorkflowStub('Report')->execute(); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "Workflow::executeNexusOperation('office', 'papers', 'sign'); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::executeNexusOperation('office', 'papers', 'sign');",
            answer: "green",
        },
    ]);
}

#[test]
fn a_timer_and_a_message_are_not_lost() {
    check_steps(&[
        Case {
            code: "Workflow::timer(60); yield $this->checks->inspect();",
            answer: "green",
        },
        Case {
            code: "$this->child->stop(); yield $this->checks->inspect();",
            answer: "green",
        },
        Case {
            code: "Workflow::newUntypedExternalWorkflowStub(new Workflow\\WorkflowExecution('a'))->signal('stop'); yield Workflow::timer(5);",
            answer: "green",
        },
    ]);
}

#[test]
fn the_start_of_a_child_is_not_its_end() {
    check_steps(&[
        Case {
            code: "$child = Workflow::newUntypedChildWorkflowStub('Report'); yield $child->start();",
            answer: "maybe lost",
        },
        Case {
            code: "$child = Workflow::newUntypedChildWorkflowStub('Report'); yield $child->start(); yield $child->getResult();",
            answer: "green",
        },
    ]);
}

#[test]
fn a_new_run_loses_the_open_operations() {
    check_steps(&[
        Case {
            code: "$this->checks->inspect(); return Workflow::continueAsNew('Case');",
            answer: "lost",
        },
        Case {
            code: "$this->checks->inspect(); yield Workflow::newContinueAsNewStub(Report::class)->run();",
            answer: "lost",
        },
        Case {
            code: "yield $this->checks->inspect(); return Workflow::continueAsNew('Case');",
            answer: "green",
        },
    ]);
}

#[test]
fn a_value_that_is_ready_at_once_starts_nothing() {
    check_steps(&[Case {
        code: "yield Workflow::now(); yield Workflow::uuid4(); yield Workflow::uuid7(); \
               yield Workflow::getVersion('a', 1, 2); yield Workflow::sideEffect(fn() => 1); \
               return Workflow::getInfo();",
        answer: "green",
    }]);
}
