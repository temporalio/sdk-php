use super::kit::{model, outcome};
use twa_model::verdict::Verdict;

const CLIENT: &str = "$client = new \\PDO('sqlite::memory:');";

#[test]
fn an_exception_that_a_catch_gets_is_possible() {
    let body = format!("{CLIENT} try {{ $client->exec('x'); }} catch (\\PDOException) {{ yield Workflow::await(fn() => false); }}");
    let outcome = outcome("exception-caught", &body, "StandardFinishes");

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["pdo::exec at src/Flow.php:41 in run raises PDOException"]);
}

#[test]
fn a_command_that_only_a_catch_sends_is_no_violation() {
    let body = format!("{CLIENT} try {{ $client->exec('x'); }} catch (\\Exception) {{ yield Workflow::executeActivity('repair'); }}");
    let outcome = outcome("exception-repair", &body, "StandardStarts_repair");

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["pdo::exec at src/Flow.php:41 in run raises Exception"]);
}

#[test]
fn a_call_without_a_handler_makes_no_second_world() {
    let model = model("exception-free", &format!("{CLIENT} $client->exec('x'); yield Workflow::timer(1);"));
    let made = "pdo::__construct at src/Flow.php:41 in run raises no exception";
    let called = "pdo::exec at src/Flow.php:41 in run raises no exception";

    assert!(model.with_exceptions(vec![]).is_none());
    assert_eq!(model.silent, [made, called]);
}

#[test]
fn a_catch_of_a_failure_of_the_sdk_makes_no_second_world() {
    let model = model("exception-sdk", &format!("{CLIENT} try {{ $client->exec('x'); yield Workflow::timer(1); }} catch (ActivityFailure) {{ }}"));

    assert!(model.with_exceptions(vec![]).is_none());
}
