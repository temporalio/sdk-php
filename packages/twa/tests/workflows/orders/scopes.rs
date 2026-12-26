use super::given::{Case, check_steps};

#[test]
fn a_scope_waits_for_its_own_operations() {
    check_steps(&[
        Case {
            code: "yield Workflow::async(function () { yield $this->checks->inspect(); });",
            answer: "green",
        },
        Case {
            code: "yield Workflow::async(function () { $this->checks->inspect(); yield Workflow::timer(5); });",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::async(fn() => $this->checks->inspect());",
            answer: "green",
        },
        Case {
            code: "$a = Workflow::async(fn() => $this->checks->inspect()); $b = Workflow::async(fn() => $this->checks->note()); yield Promise::all([$a, $b]);",
            answer: "green",
        },
    ]);
}

#[test]
fn a_scope_that_nobody_awaits_waits_for_its_operation() {
    check_steps(&[Case {
        code: "Workflow::async(function () { yield $this->checks->inspect(); }); yield Workflow::timer(5);",
        answer: "green",
    }]);
}

#[test]
fn the_code_cancels_a_scope() {
    check_steps(&[
        Case {
            code: "$scope = Workflow::async(function () { try { yield $this->checks->inspect(); } finally { yield $this->checks->close(); } }); yield Workflow::timer(5); $scope->cancel(); try { yield $scope; } catch (CanceledFailure $e) {}",
            answer: "cleanup",
        },
        Case {
            code: "$scope = Workflow::asyncDetached(function () { try { yield $this->checks->inspect(); } finally { yield $this->checks->close(); } }); yield $scope;",
            answer: "green",
        },
        Case {
            code: "$job = $this->checks->inspect(); $job->cancel(); yield Workflow::timer(5);",
            answer: "maybe lost, the code cancels one operation",
        },
    ]);
}

#[test]
fn a_saga_compensates_in_a_detached_scope() {
    check_steps(&[
        Case {
            code: "$saga = new Saga(); try { yield $this->checks->inspect(); $saga->addCompensation(fn() => $this->checks->close()); yield $this->checks->note(); } catch (\\Throwable $e) { yield $saga->compensate(); throw $e; }",
            answer: "green",
        },
        Case {
            code: "$saga = new Saga(); $saga->addCompensation(function () { $this->checks->close(); yield Workflow::timer(5); }); yield $saga->compensate();",
            answer: "maybe lost",
        },
    ]);
}

#[test]
fn a_lock_waits_for_its_function() {
    check_steps(&[
        Case {
            code: "$mutex = new Mutex(); yield Workflow::runLocked($mutex, function () { yield $this->checks->inspect(); });",
            answer: "green",
        },
        Case {
            code: "$mutex = new Mutex(); yield Workflow::runLocked($mutex, function () { $this->checks->inspect(); yield Workflow::timer(5); });",
            answer: "lost",
        },
        Case {
            code: "$mutex = new Mutex(); yield $mutex->lock(); $this->checks->inspect(); $mutex->unlock();",
            answer: "lost",
        },
    ]);
}
