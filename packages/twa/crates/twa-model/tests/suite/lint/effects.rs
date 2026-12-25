use super::{HEAD, found, lint, messages};
use crate::sdk::model::{with_flow, with_package};

#[test]
fn a_clock_in_a_method_has_the_line_of_the_clock() {
    let members = "#[WorkflowMethod] function run() { return $this->now(); }\nprivate function now() { return time(); } }";

    assert_eq!(lint("clock", members), ["3: wall clock time()"]);
}

#[test]
fn a_date_with_a_fixed_text_is_not_a_clock() {
    assert_eq!(lint("fixed-date", "#[WorkflowMethod] function run() { return new \\DateTime('2024-01-01'); } }"), [""; 0]);
}

#[test]
fn a_clock_in_a_query_is_not_repeated() {
    let members = "#[WorkflowMethod] function run() { return 1; }\n#[Workflow\\QueryMethod] function now() { return time(); } }";

    assert_eq!(lint("query-clock", members), [""; 0]);
}

#[test]
fn a_method_that_nothing_calls_is_not_read() {
    assert_eq!(lint("not-called", "#[WorkflowMethod] function run() { return 1; }\nfunction now() { return time(); } }"), [""; 0]);
}

#[test]
fn a_clock_that_only_unknown_code_can_call_is_possible() {
    let members = "#[WorkflowMethod] function run() { return absent($this); }\nfunction now() { return time(); } }";

    assert_eq!(lint("possible-clock", members), ["3: wall clock time() through the function Greetings\\Flow\\absent"]);
}

#[test]
fn a_private_method_with_a_name_that_is_not_known_is_possible() {
    let members = "#[WorkflowMethod] function run(string $name) { return $this->$name(); }\nprivate function now() { return time(); } }";

    assert_eq!(lint("name-not-known", members), ["3: wall clock time() through a method with a name that is not known"]);
}

#[test]
fn a_method_of_the_project_in_the_namespace_of_the_sdk_is_read() {
    let members = "#[WorkflowMethod] function run() { (new \\Temporal\\Own\\Logger)->debug('text'); } }\n\
        namespace Temporal\\Own; class Logger extends \\Psr\\Log\\AbstractLogger { function log($level, $message, array $context = []): void {\necho $message; } }";

    assert_eq!(lint("own-namespace", members), ["4: output echo()"]);
}

#[test]
fn a_method_in_an_array_that_the_sdk_calls_is_read() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::async([$this, 'own']); }\nfunction own() { return time(); } }";

    assert_eq!(lint("sdk-callable", members), ["3: wall clock time()"]);
}

#[test]
fn a_function_of_php_does_not_call_each_method_of_an_object() {
    let members = "#[WorkflowMethod] function run() { return count(new Items); } }\n\
        class Items implements \\Countable { function count(): int { return 1; } function now() { return time(); } }";

    assert_eq!(lint("php-function", members), [""; 0]);
}

#[test]
fn the_difference_of_options_is_an_object() {
    let members = "private \\Temporal\\Internal\\Support\\Diff $diff; #[WorkflowMethod] function run() { $this->diff = new \\Temporal\\Internal\\Support\\Diff($this);\nreturn time(); } }";

    assert_eq!(lint("typed-difference", members), ["3: wall clock time()"]);
}

#[test]
fn a_class_in_a_finding_has_the_name_of_the_source() {
    assert_eq!(lint("new-name", "#[WorkflowMethod] function run() { return new \\DateTimeImmutable(); } }"), ["2: wall clock new DateTimeImmutable()"]);
}

#[test]
fn a_static_method_in_a_finding_has_the_name_of_the_source() {
    let members = "#[WorkflowMethod] function run() { return \\Carbon\\CarbonImmutable::now(); } }";

    assert_eq!(lint("static-name", members), ["2: wall clock Carbon\\CarbonImmutable::now()"]);
}

#[test]
fn a_method_of_an_object_in_a_finding_has_the_declared_name() {
    let members = "#[WorkflowMethod] function run() { return (new \\Carbon\\Carbon('2024-01-01'))->diffInDays(); } }";

    assert_eq!(lint("declared-name", members), ["2: wall clock Carbon\\CarbonInterface::diffInDays()"]);
}

#[test]
fn a_date_text_that_is_not_known_can_read_the_clock() {
    let members = "#[WorkflowMethod] function run(string $text) { return new \\DateTimeImmutable($text); } }";

    assert_eq!(lint("date-text", members), ["2: wall clock new DateTimeImmutable() through an argument that is not known"]);
}

#[test]
fn a_clock_in_a_registered_query_is_not_repeated() {
    let members = "#[WorkflowMethod] function run() { Workflow::registerQuery('now', fn() => time()); return 1; } }";

    assert_eq!(lint("registered-query", members), [""; 0]);
}

#[test]
fn a_clock_that_a_query_and_the_run_read_is_found() {
    let members = "#[WorkflowMethod] function run() { return $this->now(); }\n#[Workflow\\QueryMethod] function now() { return time(); } }";

    assert_eq!(lint("query-and-run", members), ["3: wall clock time()"]);
}

#[test]
fn a_sleep_in_a_query_stops_the_worker() {
    let members = "#[WorkflowMethod] function run() { return 1; }\n#[Workflow\\QueryMethod] function now() { sleep(1); return 1; } }";

    assert_eq!(lint("query-sleep", members), ["3: blocking sleep sleep()"]);
}

#[test]
fn a_date_text_that_is_not_known_has_a_message_with_the_condition() {
    let members = "#[WorkflowMethod] function run(string $text) { return new \\DateTimeImmutable($text); } }";

    assert_eq!(
        messages(&with_flow("lint-date-message", &format!("{HEAD}{members}"))),
        ["An argument with no full date reads the clock, and the time is different in a replay. Use Workflow::now()."]
    );
}

const PACKAGE: &str = "class Clock { private static $last; public $at;\n\
    static function now() { return time(); }\n\
    static function keep() { self::$last = time(); return 1; }\n\
    static function made() { $own = new self; $own->at = time(); return $own; }\n\
    static function pause() { sleep(1); } }";

fn package(name: &str, body: &str) -> Vec<String> {
    found(&with_package(&format!("lint-{name}"), &format!("{HEAD}#[WorkflowMethod] function run() {{\n{body} }} }}"), PACKAGE))
}

#[test]
fn a_clock_in_a_package_has_the_line_of_the_call() {
    assert_eq!(package("package-clock", "return \\Own\\Clock::now();"), ["3: wall clock time() in now()"]);
}

#[test]
fn a_time_that_stays_in_the_package_is_not_found() {
    assert_eq!(package("package-keep", "return \\Own\\Clock::keep();"), [""; 0]);
}

#[test]
fn a_time_that_the_project_does_not_use_is_not_found() {
    assert_eq!(package("package-unused", "\\Own\\Clock::now();"), [""; 0]);
}

#[test]
fn a_time_in_an_object_of_the_package_is_found_when_the_project_reads_it() {
    assert_eq!(package("package-object", "return \\Own\\Clock::made()->at;"), ["3: wall clock time() in made()"]);
}

#[test]
fn a_sleep_in_a_package_has_the_line_of_the_call() {
    assert_eq!(package("package-sleep", "\\Own\\Clock::pause();"), ["3: blocking sleep sleep() in pause()"]);
}
