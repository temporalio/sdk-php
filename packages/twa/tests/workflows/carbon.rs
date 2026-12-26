use crate::colour::colours;
use crate::folder::{Folder, failure};
use twa::graph::Colour::{self, Green, NotKnown, Red};

const FILES: [(&str, &str); 4] = [
    (
        "vendor/nesbot/carbon/src/Carbon/Traits/Date.php",
        "<?php
namespace Carbon\\Traits;

trait Date
{
    public function __construct($time = null) { parent::__construct($time ?? 'now'); }
    public static function now(): static { return new static(); }
    public static function parse($time = null): static { return new static($time); }
    public static function createFromTimestamp($timestamp): static { return new static('@' . $timestamp); }
    public static function createFromFormat($format, $time): static { return new static($time); }
    public function diffInSeconds($date = null) { return spl_object_id($date ?? static::now()); }
    public function diffForHumans($other = null) { return ''; }
    public function isToday() { return true; }
    public function isSameUnit($unit, $date = null) { return true; }
    public function isAfter($date) { return true; }
    public function addDays($value) { return $this; }
    /** @param object|callable $macro */
    public static function macro($name, $macro) {}
    public function __call($method, $parameters) { return static::now(); }
    public static function __callStatic($method, $parameters) { return static::now(); }
}
",
    ),
    (
        "vendor/nesbot/carbon/src/Carbon/Carbon.php",
        "<?php
namespace Carbon;

/**
 * @method bool isCurrentMonth() Checks if the instance is in the same month as the current moment
 * @method $this addMonth() Add one month to the instance
 */
class Carbon extends \\DateTime { use Traits\\Date; }
",
    ),
    (
        "vendor/nesbot/carbon/src/Carbon/CarbonImmutable.php",
        "<?php
namespace Carbon;

/** @method bool isCurrentMonth() Checks if the instance is in the same month as the current moment */
class CarbonImmutable extends \\DateTimeImmutable { use Traits\\Date; }
",
    ),
    (
        "vendor/nesbot/carbon/src/Carbon/CarbonInterval.php",
        "<?php
namespace Carbon;

/** @method static CarbonInterval seconds($seconds = 1) Create instance specifying a number of seconds */
class CarbonInterval extends \\DateInterval
{
    public function __construct($years = 1) { date_default_timezone_get(); }
    public static function make($text) { return new static($text); }
    public static function diff($start, $end = null) { return new static(); }
    public static function __callStatic($method, $parameters) { return new static(); }
}
",
    ),
];

fn all_are(colour: Colour, lines: &[&str]) {
    let functions = lines.iter().enumerate();
    let functions = functions
        .map(|(row, line)| format!("function run{row}(Carbon $date, string $text) {{ {line} }}\n"));
    let code: String = functions.collect();
    let app = format!(
        "<?php
use Carbon\\{{Carbon, CarbonImmutable, CarbonInterval}};
class Day extends Carbon {{}}
class Moment extends CarbonImmutable {{ public static function now() {{ return new static('2020-01-01'); }} }}
{code}"
    );
    let names: Vec<_> = (0..lines.len()).map(|row| format!("run{row}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let files = [FILES.as_slice(), &[("app.php", &app)]].concat();
    assert_eq!(colours(&files, &names), vec![Some(colour); lines.len()]);
}

#[test]
fn the_inside_is_not_examined() {
    all_are(
        Green,
        &[
            "return CarbonInterval::seconds(5);",
            "return CarbonInterval::make('5 hours');",
            "return new CarbonInterval(5);",
            "return Carbon::createFromTimestamp(5);",
            "return $date->addDays(5);",
            "return $date->addMonth();",
        ],
    );
}

#[test]
fn the_clock_is_infected() {
    all_are(
        Red,
        &[
            "return Carbon::now();",
            "return CarbonImmutable::now();",
            "return Day::now();",
            "return new Day();",
            "return $date->isToday();",
            "return $date->isCurrentMonth();",
            "return CarbonImmutable::parse('2020-01-01')->isCurrentMonth();",
            "return array_map([Carbon::class, 'now'], []);",
        ],
    );
}

#[test]
fn a_child_can_replace_the_clock() {
    all_are(Green, &["return Moment::now();"]);
}

#[test]
fn a_given_date_is_clean() {
    all_are(
        Green,
        &[
            "return $date->diffInSeconds($date);",
            "return $date->diffInSeconds(date: Carbon::createFromTimestamp(5));",
            "return $date->diffForHumans(new DateTime('2020-01-01'));",
            "return $date->isSameUnit('day', $date);",
            "return CarbonInterval::diff('2020-01-01', '2020-01-02');",
            "return $date->isAfter('2020-01-01');",
        ],
    );
    all_are(
        Red,
        &[
            "return Carbon::createFromTimestamp(5)->diffInSeconds();",
            "return $date->diffInSeconds(null);",
            "return $date->diffInSeconds('tomorrow');",
            "return $date->diffForHumans(['parts' => 2]);",
            "return $date->diffForHumans(1);",
            "return $date->isSameUnit('day');",
            "return CarbonInterval::diff('2020-01-01');",
            "return $date->isAfter('now');",
        ],
    );
    all_are(
        NotKnown,
        &[
            "return $date->diffInSeconds($text);",
            "return $date->diffInSeconds(...[$date]);",
        ],
    );
}

#[test]
fn an_absolute_text_is_clean() {
    all_are(
        Green,
        &[
            "return Carbon::parse('2020-01-01');",
            "return new Carbon('2020-01-01');",
            "return Day::parse('2020-01-01');",
            "return Carbon::parse($date);",
            "return Carbon::parse(1577836800);",
        ],
    );
    all_are(
        Red,
        &[
            "return Carbon::parse();",
            "return Carbon::parse('tomorrow');",
            "return new Carbon('+1 day');",
        ],
    );
    all_are(
        NotKnown,
        &["return Carbon::parse($text);", "return new Day($text);"],
    );
}

#[test]
fn a_complete_format_is_clean() {
    all_are(
        Green,
        &[
            "return Carbon::createFromFormat('!Y-m-d', $text);",
            "return Carbon::createFromFormat('Y-m-d|', $text);",
            "return Carbon::createFromFormat('Y-m-d H:i', $text);",
            "return Carbon::createFromFormat('Y-m-d\\TH:i:sP', $text);",
            "return Carbon::createFromFormat('U', $text);",
        ],
    );
    all_are(
        Red,
        &[
            "return Carbon::createFromFormat('Y-m-d', $text);",
            "return Carbon::createFromFormat('H:i', $text);",
            "return Carbon::createFromFormat('m-d H:i', $text);",
            "return Carbon::createFromFormat('\\!Y-m-d', $text);",
        ],
    );
    all_are(
        NotKnown,
        &["return Carbon::createFromFormat('!' . $text, $text);"],
    );
}

#[test]
fn carbon_calls_the_given_function() {
    all_are(Red, &["Carbon::macro('clock', fn() => time());"]);
    all_are(Green, &["Carbon::macro('five', fn() => 5);"]);
}

#[test]
fn a_macro_is_not_known() {
    all_are(
        NotKnown,
        &["return Carbon::clock();", "return $date->clock();"],
    );
}

#[test]
fn the_report_tells_the_called_name() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(int $time) {
        return Carbon\\Carbon::createFromTimestamp($time)->isCurrentMonth();
    }
    #[Temporal\\Workflow\\SignalMethod]
    public function move(int $time) {
        return Carbon\\Carbon::createFromTimestamp($time)->toClock();
    }
}
";
    let files = [FILES.as_slice(), &[("app.php", app)]].concat();
    let expected = "Order::run is red
    app.php:6 return Carbon\\Carbon::createFromTimestamp($time)->isCurrentMonth();
        calls Carbon\\Carbon::isCurrentMonth
            Carbon\\Carbon::isCurrentMonth (time)

Order::move is undecided
    app.php:10 return Carbon\\Carbon::createFromTimestamp($time)->toClock();
        calls Carbon\\Carbon::toClock
            the class does not have the method, it can be a macro

Workflows: 1. Root functions: 1 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&files).check(), failure(expected));
}
