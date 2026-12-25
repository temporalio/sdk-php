use crate::colour::colours;
use twa::graph::Colour::{Green, Red};

const CARBON: (&str, &str) = (
    "vendor/carbon/carbon.php",
    "<?php
namespace Carbon;

class Clock { public static function check(): void { date_default_timezone_get(); } }
class CarbonInterval extends \\DateInterval
{
    public function __construct($years = null) { Clock::check(); }
    public static function __callStatic(string $name, array $values) {
        return array_map(fn($value) => Clock::check(), $values);
    }
    public static function create($years = null) { return new static($years); }
    public static function make($text) { Clock::check(); }
    public static function yearNoOverflow() { return new static(fn($date) => $date); }
    public static function diff($start, $end = null) { Clock::check(); }
}
class Carbon extends \\DateTime
{
    public static function make($text) { Clock::check(); }
}
",
);

#[test]
fn a_maker_of_a_duration_is_clean() {
    let app = "<?php
use Carbon\\{Carbon, CarbonInterval};
function seconds() { return CarbonInterval::seconds(5); }
function created() { return new CarbonInterval(5); }
function years() { return CarbonInterval::create(5); }
function text() { return CarbonInterval::make('5 hours'); }
function anchor() { return CarbonInterval::yearNoOverflow(); }
function child() { return Pause::hours(5); }
class Pause extends CarbonInterval {}
";
    let names = ["seconds", "created", "years", "text", "anchor", "child"];
    let expected = vec![Some(Green); names.len()];
    assert_eq!(colours(&[CARBON, ("app.php", app)], &names), expected);
}

#[test]
fn a_duration_until_now_is_infected() {
    let app = "<?php
use Carbon\\{Carbon, CarbonInterval};
function since($x) { return CarbonInterval::diff($x); }
function moment() { return Carbon::make('5 hours'); }
";
    let expected = vec![Some(Red); 2];
    assert_eq!(
        colours(&[CARBON, ("app.php", app)], &["since", "moment"]),
        expected
    );
}
