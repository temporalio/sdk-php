use super::given::{Case, check_steps};

#[test]
fn a_time_limit_ends_the_wait() {
    check_steps(&[
        Case {
            code: "yield Workflow::awaitWithTimeout(5, fn() => $this->answer !== null); $this->checks->inspect();",
            answer: "lost",
        },
        Case {
            code: "yield Workflow::await(fn() => $this->answer !== null); $this->checks->inspect();",
            answer: "maybe lost",
        },
        Case {
            code: "$job = $this->checks->inspect(); yield Workflow::awaitWithTimeout(5, $job);",
            answer: "green",
        },
    ]);
}

#[test]
fn a_wait_that_the_model_cannot_show_has_a_reason() {
    check_steps(&[
        Case {
            code: "$job = $this->checks->inspect(); yield Workflow::await(fn() => $this->answer !== null, $job);",
            answer: "maybe lost, the code waits for a condition or a promise",
        },
        Case {
            code: "yield $this->checks->inspect(); yield Workflow::await(fn() => $this->answer !== null && Workflow::allHandlersFinished());",
            answer: "the condition reads allHandlersFinished() together with other values",
        },
    ]);
}

#[test]
fn a_check_of_the_same_value_has_the_same_answer() {
    check_steps(&[
        Case {
            code: "if ($this->answer === null) { $job = $this->checks->inspect(); } if ($this->answer === null) { yield $job; }",
            answer: "maybe lost",
        },
        Case {
            code: "if ($this->answer === null) { yield $this->checks->inspect(); } else { $this->checks->note(); }",
            answer: "lost",
        },
    ]);
}
