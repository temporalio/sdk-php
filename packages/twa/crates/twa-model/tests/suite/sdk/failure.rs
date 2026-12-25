use super::model::assert_at_the_end;
use twa_model::sdk;

const FAILURE: &str = "new ApplicationFailure('no', 'Refused', true)";

fn assert_result(name: &str, body: &str, value: &str) {
    assert_at_the_end(name, body, "state.result", value);
}

#[test]
fn type_of_an_application_failure() {
    assert_result("failure-type", &format!("return ({FAILURE})->getType();"), "\"Refused\"");
}

#[test]
fn retry_of_an_application_failure() {
    assert_result("failure-retry", &format!("return ({FAILURE})->isNonRetryable();"), "TRUE");
}

#[test]
fn original_message_of_an_application_failure() {
    assert_result("failure-original", &format!("return ({FAILURE})->getOriginalMessage();"), "\"no\"");
}

#[test]
fn message_of_an_application_failure() {
    assert_result("failure-message", &format!("return ({FAILURE})->getMessage();"), "\"Refused: no\\n\\nnonRetryable=true\"");
}

#[test]
fn message_of_a_cancelled_failure() {
    assert_result("failure-cancelled", "return (new CanceledFailure('no'))->getMessage();", "\"no\"");
}

#[test]
fn catch_of_a_thrown_failure() {
    let body = format!("try {{ throw {FAILURE}; }} catch (TemporalFailure $error) {{ return $error->getType(); }}");

    assert_result("failure-caught", &body, "\"Refused\"");
}

#[test]
fn message_of_an_error_from_two_places() {
    let body = "try { if (random_int(0, 1) === 1) { throw new \\LogicException('no'); } throw new \\LogicException('no'); } catch (\\LogicException $error) { return $error->getMessage(); }";

    assert_at_the_end("failure-two-places", body, "state.result", "\"no\"");
}

#[test]
fn detail_that_a_getter_reads() {
    assert_eq!(sdk::method("Temporal\\Exception\\Failure\\ApplicationFailure::getType").unwrap().detail, Some("type"));
}

#[test]
fn type_of_an_error_with_a_wide_class() {
    let body = "try { throw new ApplicationFailure('a', 'Declined', true); } catch (\\Throwable $e) { if ($e instanceof ApplicationFailure) { return $e->getType(); } }";

    assert_at_the_end("failure-wide", body, "<<state.result, state.assumed.error>>", "<<\"Declined\", \"\">>");
}
