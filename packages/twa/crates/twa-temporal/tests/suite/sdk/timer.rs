use super::{result, sent};

#[test]
fn timer_with_a_number_of_seconds() {
    let body = "yield Workflow::timer(30);";

    assert_eq!(sent("timer-timer_with_a_number_of_seconds", body), ["NewTimer(30)"]);
}

#[test]
fn timer_with_a_text() {
    let body = "yield Workflow::timer('30 days 1500 milliseconds');";

    assert_eq!(sent("timer-timer_with_a_text", body), ["NewTimer('30 days 1500 milliseconds')"]);
}

#[test]
fn timer_of_the_current_context() {
    let body = "yield Workflow::getCurrentContext()->timer(5);";

    assert_eq!(sent("timer-timer_of_the_current_context", body), ["NewTimer(5)"]);
}

#[test]
fn timer_of_await_with_timeout() {
    let body = "yield Workflow::awaitWithTimeout(5, static fn(): bool => false);";

    assert_eq!(sent("timer-timer_of_await_with_timeout", body), ["NewTimer(5, [function])"]);
}

#[test]
fn summary_of_a_timer() {
    let body = "return \\Temporal\\Workflow\\TimerOptions::new()->withSummary('wait')->summary;";

    assert_eq!(result("timer-summary_of_a_timer", body), "'wait'");
}

#[test]
fn timer_with_a_carbon_interval() {
    let body = "yield Workflow::timer(CarbonInterval::minutes(2));";

    assert_eq!(sent("timer-timer_with_a_carbon_interval", body), ["NewTimer(new Carbon\\CarbonInterval)"]);
}
