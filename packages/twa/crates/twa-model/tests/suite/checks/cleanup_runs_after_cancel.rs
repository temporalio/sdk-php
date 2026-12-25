use super::kit::{assert_verdict, outcome, outcomes};
use twa_model::verdict::Verdict;

const CHECK: &str = "StandardCleanupRunsAfterCancel";

#[test]
fn a_command_in_a_catch_is_rejected() {
    let body = "try { yield Workflow::timer(5); } catch (CanceledFailure $error) { yield Workflow::timer(1); throw $error; }";

    assert_verdict("cleanup-catch", body, CHECK, Verdict::Violated);
}

#[test]
fn a_command_in_a_finally_is_rejected() {
    assert_verdict("cleanup-finally", "try { yield Workflow::timer(5); } finally { yield Workflow::timer(1); }", CHECK, Verdict::Violated);
}

#[test]
fn a_detached_command_in_a_catch_runs() {
    let cleanup = "yield Workflow::asyncDetached(static function () { yield Workflow::timer(1); });";
    let body = format!("try {{ yield Workflow::timer(5); }} catch (CanceledFailure $error) {{ {cleanup} throw $error; }}");

    assert_verdict("cleanup-detached", &body, CHECK, Verdict::Holds);
}

#[test]
fn a_command_after_the_try_is_no_cleanup() {
    let body = "try { yield Workflow::timer(5); } catch (CanceledFailure) { } yield Workflow::timer(1);";

    assert!(outcomes("cleanup-after", body).iter().all(|outcome| outcome.check != CHECK));
}

#[test]
fn an_unknown_call_in_a_catch_has_no_answer() {
    let body = "$stub = Unread::stub(); try { yield Workflow::timer(5); } catch (\\Throwable $error) { yield $stub->release(); throw $error; }";
    let outcome = outcome("cleanup-unknown", body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["The tool does not know a call in the cleanup: the method release of an object that is not known at src/Flow.php:41 in run."]);
}

#[test]
fn a_rejected_command_beside_an_unknown_call_is_violated() {
    let body = "$stub = Unread::stub(); try { yield Workflow::timer(5); } catch (\\Throwable $error) { yield Workflow::timer(1); yield $stub->release(); throw $error; }";

    assert_verdict("cleanup-unknown-beside", body, CHECK, Verdict::Violated);
}

#[test]
fn an_unknown_call_after_the_try_is_no_cleanup() {
    let body = "$stub = Unread::stub(); try { yield Workflow::timer(5); } catch (CanceledFailure) { } yield $stub->release();";

    assert!(outcomes("cleanup-unknown-after", body).iter().all(|outcome| outcome.check != CHECK));
}

#[test]
fn an_unknown_stub_in_a_catch_has_no_answer() {
    let stub = "$stub = Workflow::newActivityStub(getenv('CLASS'), ActivityOptions::new()->withStartToCloseTimeout(5));";
    let body = format!("{stub} try {{ yield Workflow::timer(5); }} catch (\\Throwable $error) {{ yield $stub->release(); throw $error; }}");
    let outcome = outcome("cleanup-stub", &body, CHECK);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["The tool does not know a call in the cleanup: the method release of a stub that is not known at src/Flow.php:41 in run."]);
}
