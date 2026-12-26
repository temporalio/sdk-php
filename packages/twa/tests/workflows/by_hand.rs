use crate::folder::{Folder, failure, success};

const IDS: &str = "<?php
interface Ids { public function next(): string; }
class Unique implements Ids { public function next(): string { return uniqid(); } }
";
const CLOCK: &str =
    "class Clock implements Ids { public function next(): string { return time(); } }\n";
const FIXED: &str =
    "class Fixed implements Ids { public function next(): string { return '5'; } }\n";

const SILENT: &str = "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 1 trusted. Outdated entries: 0.
";

fn order(body: &str) -> String {
    format!(
        "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {{
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(Ids $ids, bool $isFixed) {{
        {body}
    }}
}}
"
    )
}

fn folder(body: &str, ids: &str, entries: &str) -> Folder {
    let folder = Folder::with(&[("app.php", &order(body)), ("ids.php", ids)]);
    folder.trust(entries);
    folder
}

fn entry(line: &str, calls: &str, targets: &str) -> String {
    format!(
        "[[trusted]]
file = \"app.php\"
function = \"Order::run\"
line = \"{line}\"
calls = \"{calls}\"
{targets}
count = 1
"
    )
}

#[test]
fn a_red_line_that_the_user_trusts_is_silent() {
    let line = "return $isFixed ? 5 : time();";
    let folder = folder(line, IDS, &entry(line, "time", "red = [\"time\"]"));
    assert_eq!(folder.check(), success(SILENT));
}

#[test]
fn a_changed_red_line_is_an_error_again() {
    let old = "return $isFixed ? 5 : time();";
    let entry = entry(old, "time", "red = [\"time\"]");
    let folder = folder("return $isFixed ? 6 : time();", IDS, &entry);
    let expected = "Order::run is red
    app.php:6 return $isFixed ? 6 : time();
        calls time
            time (time)

twa-baseline.toml has an outdated entry: app.php Order::run
    return $isFixed ? 5 : time();
        calls time
        count 1, now 0

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_red_line_with_one_more_red_target_is_an_error_again() {
    let line = "return $ids->next();";
    let entry = entry(line, "Ids::next", "red = [\"Unique::next\"]");
    let folder = folder(line, IDS, &entry);
    assert_eq!(folder.check(), success(SILENT));
    folder.write("ids.php", &format!("{IDS}{CLOCK}"));
    let expected = "Order::run is red
    ids.php:3 class Unique implements Ids { public function next(): string { return uniqid(); } }
        in function Unique::next
        calls uniqid
            uniqid (identifiers)
        app.php:6 calls Unique::next, 1 of 2
        ids.php:3 calls uniqid (identifiers)
    ids.php:4 class Clock implements Ids { public function next(): string { return time(); } }
        in function Clock::next
        calls time
            time (time)
        app.php:6 calls Clock::next, 1 of 2
        ids.php:4 calls time (time)

twa-baseline.toml does not name each red target: app.php Order::run
    return $ids->next();
        calls Ids::next
            Clock::next

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_red_line_that_is_undecided_now_is_outdated_and_new() {
    let line = "return $ids->next();";
    let entry = entry(line, "Ids::next", "red = [\"Unique::next\"]");
    let folder = folder(line, &format!("{IDS}{FIXED}"), &entry);
    let expected = "Order::run is undecided
    app.php:6 return $ids->next();
        calls Ids::next
            Unique::next
        app.php:6 calls Unique::next, 1 of 2
        ids.php:3 calls uniqid (identifiers)

twa-baseline.toml has an outdated entry: app.php Order::run
    return $ids->next();
        calls Ids::next
        count 1, now 0

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_entry_with_possible_targets_does_not_hide_a_red_line() {
    let line = "return $isFixed ? 5 : time();";
    let folder = folder(line, IDS, &entry(line, "time", "possible = [\"time\"]"));
    let expected = "Order::run is red
    app.php:6 return $isFixed ? 5 : time();
        calls time
            time (time)

twa-baseline.toml trusts a red call: app.php Order::run
    return $isFixed ? 5 : time();
    app.php:6 calls time (time)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_generated_baseline_keeps_only_the_valid_red_entries() {
    let body = "$isFixed ? 5 : time();
        $isFixed ? 6 : uniqid();
        $ids->next();";
    let valid = entry("$isFixed ? 5 : time();", "time", "red = [\"time\"]");
    let old = entry("$isFixed ? 7 : time();", "time", "red = [\"time\"]");
    let undecided = entry(
        "$ids->next();",
        "Ids::next",
        "possible = [\"Unique::next\"]",
    );
    let folder = folder(body, &format!("{IDS}{FIXED}"), &format!("{old}\n{valid}"));
    let expected = "Order::run is red
    app.php:7 $isFixed ? 6 : uniqid();
        calls uniqid
            uniqid (identifiers)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 1 trusted. Red lines: 1 new, 1 trusted. Outdated entries: 0.
";
    assert_eq!(folder.generate(), failure(expected));
    assert_eq!(folder.baseline(), format!("{undecided}\n{valid}"));
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_trusted_red_line_hides_what_it_calls() {
    let line = "return stamp($ids);";
    let stamp = "function stamp(Ids $ids) { $ids->next(); return time(); }\n";
    let entry = entry(line, "stamp", "red = [\"stamp\"]");
    let folder = folder(line, &format!("{IDS}{FIXED}{stamp}"), &entry);
    assert_eq!(folder.check(), success(SILENT));
}

#[test]
fn a_trusted_red_line_does_not_hide_the_next_line() {
    let entry = entry("$isFixed ? 5 : time();", "time", "red = [\"time\"]");
    let folder = folder("$isFixed ? 5 : time();\n        time();", IDS, &entry);
    let expected = "Order::run is red
    app.php:7 time();
        calls time
            time (time)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 1 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_entry_with_a_wrong_call_gets_the_calls_of_the_line() {
    let line = "return $isFixed ? uniqid() : time();";
    let time = entry(line, "Order::time", "red = [\"time\"]");
    let folder = folder(line, IDS, &time);
    let expected = "Order::run is red
    app.php:6 return $isFixed ? uniqid() : time();
        calls uniqid
            uniqid (identifiers)
    app.php:6 return $isFixed ? uniqid() : time();
        calls time
            time (time)

twa-baseline.toml has an outdated entry: app.php Order::run
    return $isFixed ? uniqid() : time();
        calls Order::time
        count 1, now 0
        the line calls uniqid
        the line calls time

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_entry_with_a_wrong_target_gets_the_targets_of_the_line() {
    let line = "return $isFixed ? 5 : time();";
    let entry = entry(line, "time", "red = [\"time (time)\"]");
    let folder = folder(line, IDS, &entry);
    let expected = "Order::run is red
    app.php:6 return $isFixed ? 5 : time();
        calls time
            time (time)

twa-baseline.toml does not name each red target: app.php Order::run
    return $isFixed ? 5 : time();
        calls time
            time

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}
