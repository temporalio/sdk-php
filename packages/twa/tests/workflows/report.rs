use crate::folder::{Folder, failure, success};

#[test]
fn a_project_without_workflows_is_a_success() {
    let folder = Folder::with(&[("app.php", "<?php\nfunction run() { return time(); }\n")]);
    assert_eq!(folder.check(), success("The project has no workflows.\n"));
}

#[test]
fn a_red_root_shows_each_step_of_its_path() {
    let clocks = "<?php
interface Clock { public function now(): int; }
class SystemClock implements Clock { public function now(): int { return time(); } }
class ZoneClock implements Clock { public function now(): int { return $this->show(); }
    private function show(): int { return time(); } }
";
    let app = "<?php
use Temporal\\Workflow;
#[Workflow\\WorkflowInterface]
class Order {
    #[Workflow\\WorkflowMethod]
    public function run(array $x) {
        return array_map(
            fn($v) => uniqid(), $x);
    }
    #[Workflow\\QueryMethod]
    public function show(Clock $clock) {
        return $clock->now();
    }
    #[Workflow\\SignalMethod]
    public function add() {
        Workflow::async(fn() => time());
    }
}
";
    let folder = Folder::with(&[("app.php", app), ("vendor/clock/clock.php", clocks)]);
    let expected = "Order::run is red
    app.php:8 fn($v) => uniqid(), $x);
        in function {closure:Order::run}
        calls uniqid
            uniqid (identifiers)
        app.php:7 calls array_map
        array_map calls {closure:Order::run:8}
        app.php:8 calls uniqid (identifiers)

Order::show is red
    app.php:12 return $clock->now();
        calls Clock::now
            SystemClock::now
            ZoneClock::now
        app.php:12 calls SystemClock::now, 1 of 2
        vendor/clock/clock.php:3 calls time (time)

Order::add is red
    app.php:16 Workflow::async(fn() => time());
        in function {closure:Order::add}
        calls time
            time (time)
        app.php:16 calls Temporal\\Workflow::async
        vendor/temporal/sdk/src/Workflow.php:8 calls {closure:Order::add:16}
        app.php:16 calls time (time)

Workflows: 1. Root functions: 3 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 3 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_undecided_root_shows_the_lines_of_the_project() {
    let package = "<?php
class Text {
    public function show($x) { return $x->run(); }
    public function show5() { return 5; }
}
interface Ids { public function next(): string; }
class Unique implements Ids { public function next(): string { return uniqid(); } }
class Fixed implements Ids { public function next(): string { return ''; } }
";
    let app = "<?php
use Temporal\\Workflow;
#[Workflow\\WorkflowInterface]
class Order { public $other;
    #[Workflow\\WorkflowMethod]
    public function run(Ids $ids, $any, Text $text) {
        $this->step($ids);
        $any->run();
        $text->show($any);
        $text->show5();
        array_map($this->other, []);
    }
    private function step(Ids $ids) {
        return $ids
            ->next();
    }
}
";
    let folder = Folder::with(&[("app.php", app), ("vendor/text/text.php", package)]);
    let expected = "Order::run is undecided
    app.php:8 $any->run();
        calls mixed::run
            the type is mixed
    app.php:9 $text->show($any);
        calls Text::show
            Text::show: the type is mixed
        app.php:9 calls Text::show
        vendor/text/text.php:3 calls mixed::run: the type is mixed
    app.php:11 array_map($this->other, []);
        calls array_map
            the type is mixed
        app.php:11 calls array_map
        array_map calls $callback: the type is mixed
    app.php:15 ->next();
        calls Ids::next
            Unique::next
        app.php:15 calls Unique::next, 1 of 2
        vendor/text/text.php:7 calls uniqid (identifiers)

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 4 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_undecided_root_of_a_package_is_a_failure() {
    let package = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
abstract class Base { public $any;
    #[Temporal\\Workflow\\WorkflowMethod] public function run() { return $this->any->run(); }
}
";
    let app = "<?php\nclass Order extends Base {}\n";
    let folder = Folder::with(&[("app.php", app), ("vendor/base/base.php", package)]);
    let expected = "Base::run is undecided

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}
