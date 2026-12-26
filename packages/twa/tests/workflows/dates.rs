use crate::colour::{all_are, colours};
use crate::folder::{Folder, failure};
use twa::graph::Colour::{Green, NotKnown, PossiblyRed, Red};

const ABSOLUTE: [&str; 38] = [
    "2026-10-01",
    "2026-10-01 10:00:00",
    "2026-10-01T10:00:00Z",
    "2026-10-01T10:00:00.000+02:00",
    "2026/10/01",
    "2026-10",
    "2026-1-5",
    "10/01/2026",
    "01.10.2026",
    "01-10-2026",
    "1.5.2026",
    "20261001",
    "20261001T101010",
    "20261001101010",
    "@0",
    "@-5",
    "@1.5",
    "@1700000000 +1 day",
    "1 October 2026",
    "October 1, 2026",
    "October 1st, 2026",
    "Oct 2026",
    "1-Oct-2026",
    "Thu, 01 Oct 2026 10:00:00 +0000",
    "Thu Oct 01 10:00:00 2026",
    "first day of January 2026",
    "last monday of october 2026",
    "2026-W40",
    "2026W401",
    "0000-00-00",
    "-0001-11-30",
    "2026-10-01 +1 day",
    "2026-10-01 noon",
    "2026-10-01 today",
    "2026-10-01 tomorrow",
    "2026-10-01 first day of next month",
    "10/Oct/2026:10:00:00 +0000",
    "9999-12-31 23:59:59",
];

const RELATIVE: [&str; 28] = [
    "now",
    "today",
    "midnight",
    "noon",
    "tomorrow",
    "yesterday",
    "+1 day",
    "-1 hour",
    "10:00",
    "10:00:00",
    "2026",
    "October",
    "1 October",
    "October 1",
    "monday",
    "next monday",
    "first day of next month",
    "last day of previous month",
    "00:00:00 UTC",
    "10/01",
    "8 weeks ago",
    "00.10",
    "+2026 days",
    "1000 days ago",
    "now UTC",
    "last day of december",
    "1530",
    "may 1 10:00",
];

fn all_with_texts(texts: &[&str]) -> Vec<String> {
    let texts = texts.iter();
    texts
        .map(|text| format!("return strtotime('{text}');"))
        .collect()
}

fn lines(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

#[test]
fn an_absolute_date_is_clean() {
    all_are(Green, &lines(&all_with_texts(&ABSOLUTE)));
}

#[test]
fn a_relative_date_is_infected() {
    all_are(Red, &lines(&all_with_texts(&RELATIVE)));
}

#[test]
fn each_reader_of_a_text_examines_the_text() {
    all_are(
        Green,
        &[
            "return new DateTime('2026-10-01');",
            "return new \\DateTimeImmutable('2026-10-01', new DateTimeZone('UTC'));",
            "return date_create('2026-10-01');",
            "return date_create_immutable(datetime: '2026-10-01');",
            "return strtotime('+1 day', $x);",
        ],
    );
    all_are(
        Red,
        &[
            "return new DateTime();",
            "return new DateTime;",
            "return new DateTime('');",
            "return new DateTime(null);",
            "return new DateTime(timezone: new DateTimeZone('UTC'));",
            "return new DateTimeImmutable('now');",
            "return date_create();",
            "return date_create_immutable('tomorrow');",
            "return strtotime('+1 day', null);",
        ],
    );
}

#[test]
fn a_text_that_is_not_a_literal_is_not_known() {
    all_are(
        NotKnown,
        &[
            "return new DateTime($x);",
            "return new DateTime($x ? '2026-10-01' : 'now');",
            "return strtotime(\"$x days\");",
            "return strtotime(...$x);",
            "return date(...$x);",
        ],
    );
}

#[test]
fn a_format_that_gives_the_date_and_the_time_is_clean() {
    all_are(
        Green,
        &[
            "return DateTimeImmutable::createFromFormat('!Y-m-d', $x);",
            "return DateTime::createFromFormat('Y-m-d|', $x);",
            "return DateTime::createFromFormat('Y-m-d H:i:s', $x);",
            "return DateTimeImmutable::createFromFormat('U.u', $x);",
            "return date_create_from_format('!Y-m-d', $x);",
            "return date_create_immutable_from_format('U', $x);",
        ],
    );
    all_are(
        Red,
        &[
            "return DateTimeImmutable::createFromFormat('Y-m-d', $x);",
            "return DateTime::createFromFormat('H:i', $x);",
            "return date_create_from_format('Y-m-d', $x);",
        ],
    );
    all_are(
        NotKnown,
        &["return DateTimeImmutable::createFromFormat($x, '2026-10-01');"],
    );
}

#[test]
fn a_given_time_is_clean() {
    all_are(
        Green,
        &[
            "return date('Y', $x);",
            "return date(timestamp: $x, format: 'Y');",
            "return mktime(0, 0, 0, 10, 1, 2026);",
            "return getdate($x);",
        ],
    );
    all_are(
        Red,
        &[
            "return date('Y');",
            "return date('Y', null);",
            "return mktime(0, 0, 0, 10, 1);",
            "return getdate();",
            "return array_map('date', $x);",
        ],
    );
}

#[test]
fn a_clean_choice_is_not_a_proof() {
    let code = "return ($x ? 'date' : 'uniqid')('Y', 5);";
    all_are(PossiblyRed, &[code]);
}

#[test]
fn a_child_of_a_date_examines_the_text() {
    let code = "<?php
class Day extends DateTimeImmutable {
    const START = '2026-10-01';
    public static function start() { return new static(self::START); }
    public static function next() { return new static('tomorrow'); }
    public static function of(string $text) { return new static($text); }
}
class Moment extends DateTimeImmutable {
    public function __construct(string $text) { parent::__construct($text); }
}
";
    let names = ["Day::start", "Day::next", "Day::of", "Moment::__construct"];
    let expected = vec![Some(Green), Some(Red), Some(NotKnown), Some(NotKnown)];
    assert_eq!(colours(&[("app.php", code)], &names), expected);
}

#[test]
fn an_undecided_line_tells_that_the_text_is_not_known() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(string $day) {
        return new DateTimeImmutable($day);
    }
}
";
    let expected = "Order::run is undecided
    app.php:6 return new DateTimeImmutable($day);
        calls DateTimeImmutable::__construct
            the text of the date is not known

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&[("app.php", app)]).check(), failure(expected));
}
