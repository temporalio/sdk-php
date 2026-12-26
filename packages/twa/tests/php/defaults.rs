use crate::project::colours;
use twa::graph::Colour::{self, Green, PossiblyRed, Red};

const CLASSES: &str = "<?php
class Stamp { public function __construct() { time(); } }
class Day { public function __construct(public string $text = '') {} }
class Letter {
    public function __construct(public string $text, public $at = new Stamp(), public string $end = '') {}
    public function move(string $text, $at = new Stamp()) {}
    public static function make(string $text, $at = new Stamp()) {}
}
class Answer extends Letter {}
interface Clock { public function move(string $text, $at = new Stamp()); }
class SlowClock implements Clock { public function move(string $text, $at = new Stamp()) {} }
class FastClock implements Clock { public function move(string $text, $at = new Stamp()) {} }
interface Watch { public function move(string $text, $at = null); public function turn($at = null); }
class OldWatch implements Watch {
    public function move(string $text, $at = new Stamp()) {}
    public function turn($at = new Stamp()) {}
}
class NewWatch implements Watch {
    public function move(string $text, $at = new Day()) {}
    public function turn($at = null) { time(); }
}
trait Copies { public function copy(string $text, $of = new self('')) {} }
class Late { use Copies; public function __construct(string $text) { time(); } }
class Early { use Copies; public function __construct(string $text) {} }
function sent(string $text, $at = new Stamp()) {}
function wrapped($letter = new Letter('')) {}
function dated($letter = new Letter('', new Day())) {}
function late(string $text, $at = new Stamp()) { time(); }
function each(callable $step, array $xs, $at = new Day()) { return array_map(fn($x) => $step($x), $xs); }
";

const PARAMETERS: &str = "array $xs, Day $day, Letter $letter, Clock $clock, Watch $watch, \
                          Late $late, Early $early";

fn all_are(colour: Colour, lines: &[&str]) {
    let functions = lines.iter().enumerate();
    let functions =
        functions.map(|(row, line)| format!("function run{row}({PARAMETERS}) {{ {line}; }}\n"));
    let code = format!("{CLASSES}{}", functions.collect::<String>());
    let colours = colours(&[("app.php", &code)]);
    let colour_of = |name: String| {
        let mut colours = colours.iter();
        colours
            .find(|(function, _)| *function == name)
            .map(|found| found.1)
    };
    let found = lines.iter().enumerate();
    let found = found.map(|(row, line)| (*line, colour_of(format!("run{row}"))));
    let different = found.filter(|(_, found)| *found != Some(colour));
    assert_eq!(different.collect::<Vec<_>>(), []);
}

#[test]
fn a_default_value_runs_without_the_argument() {
    all_are(
        Red,
        &[
            "new Letter('')",
            "new Letter(text: '')",
            "new Letter('', end: '')",
            "new Answer('')",
            "new class('') extends Letter {}",
            "$letter->move('')",
            "Letter::make('')",
            "sent('')",
            "'' |> sent(...)",
            "wrapped()",
        ],
    );
}

#[test]
fn a_default_value_does_not_run_with_the_argument() {
    all_are(
        Green,
        &[
            "new Letter('', $day)",
            "new Letter('', null)",
            "new Letter('', at: $day)",
            "new Letter(at: $day, text: '')",
            "new Answer('', $day)",
            "new class('', $day) extends Letter {}",
            "$letter->move('', $day)",
            "Letter::make('', at: $day)",
            "sent('', $day)",
            "wrapped($letter)",
            "dated()",
        ],
    );
}

#[test]
fn an_unpacked_array_can_have_the_argument() {
    all_are(
        PossiblyRed,
        &[
            "new Letter(...$xs)",
            "new Letter('', ...$xs)",
            "$letter->move(...$xs)",
            "sent('', ...$xs)",
        ],
    );
    all_are(
        Green,
        &["new Letter('', $day, ...$xs)", "sent(...$xs, at: $day)"],
    );
}

#[test]
fn a_function_without_a_name_has_default_values() {
    all_are(
        Red,
        &[
            "(function ($at = new Stamp()) {})()",
            "(fn($at = new Stamp()) => 1)()",
            "(fn($at = new Stamp()) => 1)->__invoke()",
            "(fn($at = new Stamp()) => 1)->call($day)",
        ],
    );
    all_are(
        Green,
        &[
            "(function ($at = new Stamp()) {})($day)",
            "(fn($at = new Stamp()) => 1)(at: $day)",
            "(fn($at = new Stamp()) => 1)->__invoke($day)",
            "(fn($at = new Stamp()) => 1)->call($day, $day)",
            "fn($at = new Stamp()) => 1",
        ],
    );
}

#[test]
fn the_first_argument_of_a_call_with_an_object_is_the_object() {
    all_are(
        Red,
        &["(function (callable $step) { $step(); })->call($day, fn() => time())"],
    );
    all_are(PossiblyRed, &["(fn($at = new Stamp()) => 1)->call(...$xs)"]);
}

#[test]
fn each_target_has_its_own_default_value() {
    all_are(Red, &["$clock->move('')", "$watch->turn()"]);
    all_are(PossiblyRed, &["$watch->move('')", "$watch->turn($day)"]);
    all_are(Green, &["$clock->move('', $day)", "$watch->move('', $day)"]);
}

#[test]
fn the_caller_of_a_given_function_is_not_known() {
    all_are(
        PossiblyRed,
        &[
            "array_map('sent', $xs)",
            "array_map(sent(...), $xs)",
            "array_map([$letter, 'move'], $xs)",
            "array_map(fn($x, $at = new Stamp()) => 1, $xs)",
            "each(sent(...), $xs)",
        ],
    );
    all_are(
        Red,
        &["array_map('late', $xs)", "each(fn($x) => time(), $xs)"],
    );
    all_are(
        Green,
        &["array_map('dated', $xs)", "each(fn($x) => 1, $xs)"],
    );
}

#[test]
fn a_default_value_belongs_to_the_class_of_the_object() {
    all_are(Red, &["$late->copy('')"]);
    all_are(Green, &["$late->copy('', $day)", "$early->copy('')"]);
}

#[test]
fn a_function_does_not_have_the_colour_of_its_default_value() {
    let code = "function sent($at = new Stamp()) {}\nfunction kept() { static $at = new Stamp(); }\n#[Tag(new Stamp())] function tagged() {}\n";
    let stamp = "<?php\nclass Stamp { public function __construct() { time(); } }\n";
    let expected = [
        ("Stamp::__construct", Red),
        ("sent", Green),
        ("kept", Red),
        ("tagged", Green),
        ("sent", Red),
    ];
    assert_eq!(
        colours(&[("app.php", &format!("{stamp}{code}"))]),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}
