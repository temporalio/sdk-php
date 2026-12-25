use super::kit::outcome;
use std::fs;
use std::path::Path;
use twa_model::verdict::{Outcome, Verdict};

const BOOKING: &str = "<?php
namespace Greetings\\Flow;

#[\\Temporal\\Activity\\ActivityInterface]
interface Booking
{
    public function cancel(string $what): void;
}
";

fn cancelled(name: &str, cancel: Option<&str>) -> Outcome {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("php-check-{name}/src"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Booking.php"), BOOKING).unwrap();
    if let Some(body) = cancel {
        let class = format!(
            "<?php\nnamespace Greetings\\Flow;\n\nfinal class Hotel implements Booking\n{{\n    public function cancel(string $what): void\n    {{\n        {body}\n    }}\n}}\n"
        );
        fs::write(folder.join("Hotel.php"), class).unwrap();
    }
    let compensation = "$saga->addCompensation(static fn() => yield $booking->cancel('room'));";
    let stub = "$booking = Workflow::newActivityStub(Booking::class, ActivityOptions::new()->withStartToCloseTimeout(5));";

    outcome(name, &format!("{stub} $saga = new Saga(); {compensation} {compensation} yield $saga->compensate();"), "StandardCompensationsAllStart")
}

#[test]
fn an_implementation_that_throws_a_final_failure_is_violated() {
    let outcome = cancelled("throws-final", Some("throw new \\Temporal\\Exception\\Failure\\ApplicationFailure('no', 'Sold', true);"));

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert_eq!(outcome.reasons, Vec::<String>::new());
}

#[test]
fn an_implementation_that_throws_a_plain_exception_is_possible() {
    let outcome = cancelled("throws-plain", Some("throw new \\RuntimeException('no');"));

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["ApplicationFailure of cancel needs a run timeout of the client"]);
}

#[test]
fn an_activity_without_an_implementation_is_possible() {
    let outcome = cancelled("throws-unknown", None);
    let need = "an implementation that throws it with nonRetryable, and the tool finds no implementation in the project, or a run timeout of the client";

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, [format!("ApplicationFailure of cancel needs {need}")]);
}

#[test]
fn an_implementation_that_is_too_large_to_read_is_possible() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("php-check-throws-large/src");
    let work = "if ($what === 'room') { $what = 'house'; } ".repeat(3000);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Large.php"), format!("<?php\nnamespace Greetings\\Flow;\n\nfinal class Large\n{{\n    public static function work(string $what): void\n    {{\n        {work}\n    }}\n}}\n")).unwrap();
    let outcome = cancelled("throws-large", Some("Large::work($what);"));
    let need = "an implementation that throws it with nonRetryable, and the tool does not read the body of work, it needs too much work at line 8, or a run timeout of the client";

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, [format!("ApplicationFailure of cancel needs {need}")]);
}
