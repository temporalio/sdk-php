use crate::folder::{Folder, failure, success};

const IDS: &str = "<?php
interface Ids { public function next(): string; }
class Unique implements Ids { public function next(): string { return uniqid(); } }
class Fixed implements Ids { public function next(): string { return ''; } }
";

const BASELINE: &str = "[[trusted]]
file = \"app.php\"
function = \"Order::run\"
line = \"return $ids->next();\"
calls = \"Ids::next\"
possible = [\"Unique::next\"]
count = 1
";

const NEW: &str = "Order::run is undecided
    app.php:6 return $ids->next();
        calls Ids::next
            Unique::next
        app.php:6 calls Unique::next, 1 of 2
        ids.php:3 calls uniqid (identifiers)

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";

const SILENT: &str = "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 1 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";

fn order(body: &str) -> String {
    format!(
        "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {{
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(Ids $ids) {{
{body}
    }}
}}
"
    )
}

fn folder_with_a_baseline(body: &str) -> Folder {
    let folder = Folder::with(&[("app.php", &order(body)), ("ids.php", IDS)]);
    folder.generate();
    folder
}

#[test]
fn a_new_line_is_a_failure() {
    let body = "        return $ids->next();";
    let folder = Folder::with(&[("app.php", &order(body)), ("ids.php", IDS)]);
    assert_eq!(folder.check(), failure(NEW));
}

#[test]
fn a_written_line_is_silent() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    assert_eq!(folder.baseline(), BASELINE);
    assert_eq!(folder.check(), success(SILENT));
    assert_eq!(folder.generate(), success(SILENT));
    assert_eq!(folder.baseline(), BASELINE);
}

#[test]
fn a_moved_line_is_silent() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    folder.write("app.php", &order("\n\n    return $ids->next();"));
    assert_eq!(folder.check(), success(SILENT));
}

#[test]
fn a_moved_closure_is_silent() {
    let folder = folder_with_a_baseline("        array_map(fn($x) => $ids->next(), []);");
    let before = folder.baseline();
    let moved = order("\n\n        array_map(fn($x) => $ids->next(), []);");
    folder.write("app.php", &moved);
    assert_eq!(folder.check(), success(SILENT));
    folder.generate();
    assert_eq!(folder.baseline(), before);
}

#[test]
fn a_changed_line_is_outdated_and_new() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    folder.write("app.php", &order("        return $ids->next() . '';"));
    let expected = "Order::run is undecided
    app.php:6 return $ids->next() . '';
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
fn a_line_that_is_green_now_is_outdated() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    folder.write("ids.php", &IDS.replace("uniqid()", "'5'"));
    let expected = "twa-baseline.toml has an outdated entry: app.php Order::run
    return $ids->next();
        calls Ids::next
        count 1, now 0

Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), success(expected));
}

#[test]
fn a_line_that_is_red_now_is_a_failure() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    folder.write("ids.php", &IDS.replace("return ''", "return time()"));
    let expected = "Order::run is red
    ids.php:3 class Unique implements Ids { public function next(): string { return uniqid(); } }
        in function Unique::next
        calls uniqid
            uniqid (identifiers)
        app.php:6 calls Unique::next, 1 of 2
        ids.php:3 calls uniqid (identifiers)
    ids.php:4 class Fixed implements Ids { public function next(): string { return time(); } }
        in function Fixed::next
        calls time
            time (time)
        app.php:6 calls Fixed::next, 1 of 2
        ids.php:4 calls time (time)

twa-baseline.toml trusts a red call: app.php Order::run
    return $ids->next();
    app.php:6 calls Unique::next, 1 of 2
    ids.php:3 calls uniqid (identifiers)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_line_with_one_more_red_target_is_new() {
    let folder = folder_with_a_baseline("        return $ids->next();");
    let class = "class Clock implements Ids { public function next(): string { return time(); } }";
    folder.write("ids.php", &format!("{IDS}{class}\n"));
    let expected = "Order::run is undecided
    app.php:6 return $ids->next();
        calls Ids::next
            Clock::next
            Unique::next
        app.php:6 calls Unique::next, 1 of 3
        ids.php:3 calls uniqid (identifiers)

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_line_with_one_less_red_target_is_silent() {
    let class = "class Clock implements Ids { public function next(): string { return time(); } }";
    let folder = Folder::with(&[
        ("app.php", &order("        return $ids->next();")),
        ("ids.php", &format!("{IDS}{class}\n")),
    ]);
    folder.generate();
    folder.write("ids.php", IDS);
    assert_eq!(folder.check(), success(SILENT));
}

#[test]
fn two_equal_lines_are_one_entry() {
    let folder = folder_with_a_baseline("        $ids->next();\n        $ids->next();");
    let entry = BASELINE
        .replace("return ", "")
        .replace("count = 1", "count = 2");
    assert_eq!(folder.baseline(), entry);
    folder.write("app.php", &order("        $ids->next();"));
    let expected = "twa-baseline.toml has an outdated entry: app.php Order::run
    $ids->next();
        calls Ids::next
        count 2, now 1

Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 1 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), success(expected));
}
