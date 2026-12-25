use super::result;

#[test]
fn type_of_an_application_failure() {
    let body = "return (new ApplicationFailure('no', 'Refused', true))->getType();";

    assert_eq!(result("failure-type_of_an_application_failure", body), "string");
}

#[test]
fn retry_of_an_application_failure() {
    let body = "return (new ApplicationFailure('no', 'Refused', true))->isNonRetryable();";

    assert_eq!(result("failure-retry_of_an_application_failure", body), "false|true");
}

#[test]
fn original_message_of_an_application_failure() {
    let body = "return (new ApplicationFailure('no', 'Refused', true))->getOriginalMessage();";

    assert_eq!(result("failure-original_message_of_an_application_failure", body), "string");
}

#[test]
fn catch_of_a_thrown_failure() {
    let body = "try { throw new ApplicationFailure('no', 'Refused', true); } catch (ApplicationFailure $error) { return $error->getType(); }";

    assert_eq!(result("failure-catch_of_a_thrown_failure", body), "string");
}
