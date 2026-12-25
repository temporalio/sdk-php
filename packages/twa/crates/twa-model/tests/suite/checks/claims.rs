use super::kit::verdict_of;
use crate::sdk::model::{with_flow, with_package};
use twa_model::verdict::{Outcome, Verdict};

const ERROR: &str = "StandardNoPhpError";
const CLAIM: &str = "the comment @method clock at src/Flow.php:46";
const KIND: &str = "$kind = yield Workflow::executeActivity('kind', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');";
const CLOCK: &str = "class Clock { function first() { throw new \\TypeError('no'); } function second() { return 1; } }\n\
    /** @method static Clock clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

fn outcome(name: &str, body: &str, check: &str) -> Outcome {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("BODY;", body, 1);
    let name = format!("claim-{name}");

    verdict_of(&name, &with_flow(&name, &format!("{flow}\n{CLOCK}")), check)
}

#[test]
fn an_error_that_a_claim_reaches_is_possible() {
    let outcome = outcome("reaches", "Own::clock()->first();", ERROR);

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["PHP raises TypeError: no", CLAIM]);
}

#[test]
fn an_error_before_a_claim_is_violated() {
    let body = format!("{KIND} if ($kind === 'a') {{ throw new \\TypeError('no'); }} Own::clock()->second();");

    assert_eq!(outcome("before", &body, ERROR).verdict, Verdict::Violated);
}

#[test]
fn a_comment_with_a_class_that_does_not_exist_is_no_claim() {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("BODY;", "Own::clock();", 1);
    let own = CLOCK.replace("static Clock", "static Missing");
    let outcome = verdict_of("claim-missing", &with_flow("claim-missing", &format!("{flow}\n{own}")), "StandardCanFinish");

    assert_eq!(outcome.reasons, [""; 0]);
}

#[test]
fn a_verdict_that_holds_names_the_claim() {
    let outcome = outcome("holds", "Own::clock()->second();", "StandardCanFinish");

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(outcome.reasons, ["The verdict trusts the comment @method clock at src/Flow.php:46."]);
}

fn with_maker(name: &str, maker: &str, body: &str, check: &str) -> Outcome {
    let flow = include_str!("../../php/greetings/Flow.php").replacen("BODY;", body, 1);
    let library = format!("{maker} class Clock {{ function second() {{ return 1; }} }}");

    verdict_of(name, &with_package(name, &flow, &library), check)
}

#[test]
fn a_start_that_a_claim_of_a_package_prevents_is_possible() {
    let start = "yield Workflow::executeActivity('late', [], ActivityOptions::new()->withStartToCloseTimeout(5));";
    let body = format!("{KIND} (new \\Own\\Maker)->clock()->second(); if ($kind . 'b' === 'a') {{ {start} }}");
    let maker = "class Maker { function clock() { return $this->made(); } /** @return Clock */ function made() { return absent(); } }";
    let outcome = with_maker("claim-package", maker, &body, "StandardStarts_late");

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["the comment @return made at vendor/own/Own.php:1"]);
}

#[test]
fn a_comment_of_a_constructor_is_no_claim() {
    let maker = "class Maker { function made() { return new Second; } } class Second { /** @return Clock */ function __construct() { absent(); } }";
    let outcome = with_maker("claim-constructor", maker, "(new \\Own\\Maker)->made();", "StandardCanFinish");

    assert_eq!(outcome.reasons, [""; 0]);
}
