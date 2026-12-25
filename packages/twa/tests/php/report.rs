use crate::project::{infected, read};
use twa::report::report;

#[test]
fn the_report_shows_each_step_of_the_path() {
    let clocks = "<?php
interface Clock { public function now(): int; }
class SystemClock implements Clock { public function now(): int { return time(); } }
class FixedClock implements Clock { public function now(): int { return 5; } }
";
    let app = "<?php
function show(Clock $clock) {
    return $clock->now();
}
function all(array $x) {
    return array_map(
        fn($v) => uniqid(), $x);
}
function any($x) { return $x->run(); }
function five() { return 5; }
";
    let project = read(&[("app.php", app), ("vendor/clock/clock.php", clocks)]);
    let expected = "show
    app.php:3 calls SystemClock::now, 1 of 2
    vendor/clock/clock.php:3 calls time

all
    app.php:6 calls array_map
    array_map calls {closure:all:7}
    app.php:7 calls uniqid

{closure:all:7}
    app.php:7 calls uniqid

3 red, 1 grey, 1 green
";
    assert_eq!(report(&project, &infected(&project)), expected);
}
