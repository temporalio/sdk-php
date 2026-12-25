use super::model::{assert_at_the_end, assert_sent};

fn assert_timer(name: &str, interval: &str, seconds: &str, milliseconds: &str) {
    let value = format!("<<{seconds}, {milliseconds}>>");

    assert_sent(name, &format!("yield Workflow::timer({interval});"), "NewTimer", "<<sent.seconds, sent.milliseconds>>", &value);
}

#[test]
fn timer_with_a_number_of_seconds() {
    assert_timer("timer-seconds", "30", "30", "0");
}

#[test]
fn timer_with_a_text() {
    assert_timer("timer-text", "'30 days 1500 milliseconds'", "2592001", "500");
}

#[test]
fn timer_with_a_carbon_interval() {
    assert_timer("timer-carbon", "CarbonInterval::minutes(2)", "120", "0");
}

#[test]
fn timer_with_one_unit() {
    assert_timer("timer-unit", "CarbonInterval::hour()", "3600", "0");
}

#[test]
fn timer_with_years() {
    assert_timer("timer-years", "CarbonInterval::years(2)", "58060800", "0");
}

#[test]
fn timer_with_an_unknown_interval() {
    assert_timer("timer-unknown", "CarbonInterval::minutes(random_int(1, 2))", "Opaque", "Opaque");
}

#[test]
fn total_of_an_interval() {
    let body = "return \\Temporal\\Internal\\Support\\DateInterval::parse(10)->totalMicroseconds >= 0;";

    assert_at_the_end("interval-total", body, "state.result", "TRUE");
}

#[test]
fn summary_of_a_timer() {
    let body = "return \\Temporal\\Workflow\\TimerOptions::new()->withSummary('wait')->summary;";

    assert_at_the_end("timer-summary", body, "state.result", "\"wait\"");
}

#[test]
fn an_accepted_interval() {
    let body = "\\assert(\\Temporal\\Internal\\Support\\DateInterval::assert(10)); return 'a';";

    assert_at_the_end("interval-accepted", body, "<<state.result, state.assumed.error>>", "<<\"a\", \"\">>");
}
