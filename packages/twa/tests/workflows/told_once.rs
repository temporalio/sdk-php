use crate::folder::{Folder, failure};

const HELPER: &str = "<?php
namespace App;

use Lib\\Config;

final class Options {
    public static function make(bool $isLong) {
        $first = Config::get('first');
        $second = Config::get('second') . Config::get('second');
        return $isLong ? self::read($first) : $second;
    }
    private static function read($x) {
        return Config::all();
    }
}
";

const CONFIG: &str = "<?php
namespace Lib;

final class Config {
    public static function get(string $name) { return self::load(); }
    public static function all() { return self::load(); }
    private static function load() { return self::open(); }
    private static function open() { return getenv('X'); }
}
";

fn order(body: &str) -> String {
    format!(
        "<?php
namespace App;

use Temporal\\Workflow;

#[Workflow\\WorkflowInterface]
final class Order {{
{body}
}}
"
    )
}

fn folder(body: &str, helper: &str, config: &str) -> Folder {
    Folder::with(&[
        ("src/Order.php", &order(body)),
        ("src/Options.php", helper),
        ("vendor/lib/config/Config.php", config),
    ])
}

const TWO_METHODS: &str = "    #[Workflow\\WorkflowMethod]
    public function run() { return Options::make(true); }
    #[Workflow\\QueryMethod]
    public function show() {
        $time = time();
        return $this->options();
    }
    private function options() { return Options::make(false); }";

#[test]
fn a_red_line_has_its_description_in_the_first_method() {
    let expected = "App\\Order::run is red
    src/Options.php:8 $first = Config::get('first');
        in function App\\Options::make
        calls Lib\\Config::get
            Lib\\Config::get
        src/Order.php:9 calls App\\Options::make
        src/Options.php:8 calls Lib\\Config::get
        vendor/lib/config/Config.php:5 calls Lib\\Config::load
        vendor/lib/config/Config.php:7 calls Lib\\Config::open
        vendor/lib/config/Config.php:8 calls getenv (the host)
    src/Options.php:9 $second = Config::get('second') . Config::get('second');
        in function App\\Options::make
        calls Lib\\Config::get
            Lib\\Config::get
        count 2
        as above to getenv (the host)
    src/Options.php:13 return Config::all();
        in function App\\Options::read
        calls Lib\\Config::all
            Lib\\Config::all
        src/Order.php:9 calls App\\Options::make
        src/Options.php:10 calls App\\Options::read
        src/Options.php:13 calls Lib\\Config::all
        vendor/lib/config/Config.php:6 calls Lib\\Config::load, then as above to getenv (the host)

App\\Order::show is red
    src/Order.php:12 $time = time();
        calls time
            time (time)
    2 red lines, described in App\\Order::run
        src/Options.php:8 $first = Config::get('first');
        src/Options.php:9 $second = Config::get('second') . Config::get('second');
        src/Order.php:13 calls App\\Order::options
        src/Order.php:15 calls App\\Options::make
    1 red line, described in App\\Order::run
        src/Options.php:13 return Config::all();
        as above to App\\Options::make
        src/Options.php:10 calls App\\Options::read

Workflows: 1. Root functions: 2 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 5 new, 0 trusted. Outdated entries: 0.
";
    let folder = folder(TWO_METHODS, HELPER, CONFIG);
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_undecided_line_has_its_description_in_the_first_method() {
    let config = CONFIG.replace("getenv('X')", "json_decode('{}')->read()");
    let expected = "App\\Order::show is red
    src/Order.php:12 $time = time();
        calls time
            time (time)
    and has undecided lines
    src/Options.php:8 $first = Config::get('first');
        calls Lib\\Config::get
            Lib\\Config::open: the type is mixed
        vendor/lib/config/Config.php:5 calls Lib\\Config::load
        vendor/lib/config/Config.php:7 calls Lib\\Config::open
        vendor/lib/config/Config.php:8 calls mixed::read: the type is mixed
    src/Options.php:9 $second = Config::get('second') . Config::get('second');
        calls Lib\\Config::get
            Lib\\Config::open: the type is mixed
        count 2
        as above to mixed::read: the type is mixed
    src/Options.php:13 return Config::all();
        calls Lib\\Config::all
            Lib\\Config::open: the type is mixed
        vendor/lib/config/Config.php:6 calls Lib\\Config::load, then as above to mixed::read: the type is mixed

App\\Order::run is undecided
    3 undecided lines, described in App\\Order::show
        src/Options.php:8 $first = Config::get('first');
        src/Options.php:9 $second = Config::get('second') . Config::get('second');
        src/Options.php:13 return Config::all();

Workflows: 1. Root functions: 1 red, 1 undecided, 0 green. Undecided lines: 4 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    let folder = folder(TWO_METHODS, HELPER, &config);
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn lines_with_the_same_path_have_one_description() {
    let clocks = "<?php
namespace Lib;

interface Clock { public function now(); }
final class SystemClock implements Clock { public function now() { return time(); } }
final class ZoneClock implements Clock { public function now() { return time() + 5; } }
";
    let body = "    #[Workflow\\WorkflowMethod]
    public function run(\\Lib\\Clock $clock) {
        $clock->now();
        return $clock->now();
    }";
    let expected = "App\\Order::run is red
    src/Order.php:10 $clock->now();
    src/Order.php:11 return $clock->now();
        calls Lib\\Clock::now
            Lib\\SystemClock::now
            Lib\\ZoneClock::now
        src/Order.php:10 calls Lib\\SystemClock::now, 1 of 2
        vendor/lib/config/Config.php:5 calls time (time)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder(body, HELPER, clocks).check(), failure(expected));
}

#[test]
fn a_step_in_the_code_of_the_project_is_always_there() {
    let logger = "<?php
namespace Lib;

trait Log {
    public function info($text) { $this->log($text); }
    public function debug($text) { $this->info($text); }
}
";
    let helper = "<?php
namespace App;

final class Logger {
    use \\Lib\\Log;
    public function log($text) { file_put_contents('x', $text); }
}
";
    let body = "    #[Workflow\\WorkflowMethod]
    public function run(Logger $logger) {
        $logger->info('first');
        $logger->debug('second');
    }";
    let expected = "App\\Order::run is red
    src/Order.php:10 $logger->info('first');
        calls App\\Logger::info
            Lib\\Log::info
        vendor/lib/config/Config.php:5 calls App\\Logger::log
        src/Options.php:6 calls file_put_contents (files)
    src/Order.php:11 $logger->debug('second');
        calls App\\Logger::debug
            Lib\\Log::debug
        vendor/lib/config/Config.php:6 calls Lib\\Log::info, then as above to App\\Logger::log
        src/Options.php:6 calls file_put_contents (files)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder(body, helper, logger).check(), failure(expected));
}
