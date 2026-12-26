use super::given::{Case, check_steps};

#[test]
fn a_cleanup_cannot_start_in_a_cancelled_scope() {
    check_steps(&[
        Case {
            code: "try { yield $this->checks->inspect(); } catch (\\Throwable $e) { yield $this->checks->close(); throw $e; }",
            answer: "cleanup",
        },
        Case {
            code: "try { yield $this->checks->inspect(); } finally { yield $this->checks->close(); }",
            answer: "cleanup",
        },
        Case {
            code: "try { yield $this->checks->inspect(); } finally { yield Workflow::asyncDetached(function () { yield $this->checks->close(); }); }",
            answer: "green",
        },
        Case {
            code: "try { yield $this->checks->inspect(); } finally { $this->running = 0; }",
            answer: "green",
        },
    ]);
}

#[test]
fn a_catch_takes_the_errors_of_its_classes() {
    let with = |class: &'static str, answer| (class, answer);
    let classes = [
        with("\\Throwable", "cleanup"),
        with("\\Exception", "cleanup"),
        with("\\RuntimeException", "cleanup"),
        with("CanceledFailure", "cleanup"),
        with("ActivityFailure", "green"),
        with("ChildWorkflowFailure", "green"),
        with("\\LogicException", "green"),
        with("NoPaper", "green"),
        with("NoPaper | CanceledFailure", "cleanup"),
    ];
    let cases = classes.map(|(class, answer)| {
        let code = format!(
            "try {{ yield $this->checks->inspect(); }} catch ({class} $e) {{ yield $this->checks->close(); }}"
        );
        Case {
            code: code.leak(),
            answer,
        }
    });
    check_steps(&cases);
}

#[test]
fn an_error_goes_to_the_first_catch_that_takes_it() {
    check_steps(&[
        Case {
            code: "try { yield $this->checks->inspect(); } catch (CanceledFailure $e) { throw $e; } catch (\\Throwable $e) { yield $this->checks->close(); }",
            answer: "green",
        },
        Case {
            code: "$job = $this->checks->inspect(); try { throw new NoPaper(); } catch (NoInk $e) { yield $job; }",
            answer: "green",
        },
        Case {
            code: "$job = $this->checks->inspect(); try { throw new NoPaper(); } catch (NoPaper $e) { return 1; } yield $job;",
            answer: "lost",
        },
        Case {
            code: "$job = $this->checks->inspect(); try { throw new NoPaper(); } catch (NoInk $e) { return 1; } yield $job;",
            answer: "green",
        },
        Case {
            code: "$job = $this->checks->inspect(); try { throw new CanceledFailure('a'); } catch (CanceledFailure $e) { return 1; } yield $job;",
            answer: "lost",
        },
    ]);
}

#[test]
fn a_generator_that_starts_after_the_cancel_runs() {
    check_steps(&[
        Case {
            code: "try { yield $this->checks->inspect(); } finally { yield (function () { yield $this->checks->close(); })(); }",
            answer: "green",
        },
        Case {
            code: "try { yield $this->checks->inspect(); } finally { yield from (function () { yield $this->checks->close(); })(); }",
            answer: "cleanup",
        },
    ]);
}
