use crate::folder::{Folder, failure, success};

fn workflows(step: &str, fast: &str, slow: &str) -> String {
    format!(
        "<?php
use Temporal\\Workflow;
#[Workflow\\WorkflowInterface]
abstract class Order {{
    #[Workflow\\WorkflowMethod]
    public function run(Ids $ids) {{
        $this->step($ids);
    }}
    protected function step(Ids $ids) {{
        {step}
    }}
}}
class FastOrder extends Order {{ {fast} }}
class SlowOrder extends Order {{ {slow} }}
interface Ids {{ public function next(): string; }}
class Unique implements Ids {{ public function next(): string {{ return uniqid(); }} }}
class Fixed implements Ids {{ public function next(): string {{ return ''; }} }}
"
    )
}

#[test]
fn each_workflow_calls_its_own_method() {
    let app = workflows(
        "$this->show();",
        "protected function show() { return 1; }",
        "protected function show() { return time(); }",
    );
    let expected = "Order::run is red
    app.php:14 class SlowOrder extends Order { protected function show() { return time(); } }
        in function SlowOrder::show
        calls time
            time (time)
        app.php:7 calls Order::step
        app.php:10 calls SlowOrder::show
        app.php:14 calls time (time)

Workflows: 2. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(
        Folder::with(&[("app.php", &app)]).check(),
        failure(expected)
    );
}

#[test]
fn an_inherited_line_of_two_workflows_appears_once() {
    let app = workflows(
        "$ids->next(); $this->show();",
        "protected function show() { return 1; }",
        "protected function show() { return 2; }",
    );
    let expected = "Order::run is undecided
    app.php:10 $ids->next(); $this->show();
        calls Ids::next
            Unique::next
        app.php:10 calls Unique::next, 1 of 2
        app.php:16 calls uniqid (identifiers)

Workflows: 2. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(
        Folder::with(&[("app.php", &app)]).check(),
        failure(expected)
    );
}

#[test]
fn an_entry_trusts_an_inherited_line_for_each_workflow() {
    let app = workflows(
        "$ids->next(); $this->show();",
        "protected function show() { return 1; }",
        "protected function show() { return 2; }",
    );
    let folder = Folder::with(&[("app.php", &app)]);
    folder.generate();
    let baseline = "[[trusted]]
file = \"app.php\"
function = \"Order::step\"
line = \"$ids->next(); $this->show();\"
calls = \"Ids::next\"
possible = [\"Unique::next\"]
count = 1
";
    let expected = "Workflows: 2. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 1 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.baseline(), baseline);
    assert_eq!(folder.check(), success(expected));
}

#[test]
fn an_entry_of_the_user_trusts_an_inherited_red_line_for_each_workflow() {
    let app = workflows(
        "time(); $this->show();",
        "protected function show() { return 1; }",
        "protected function show() { return 2; }",
    );
    let folder = Folder::with(&[("app.php", &app)]);
    folder.trust(
        "[[trusted]]
file = \"app.php\"
function = \"Order::step\"
line = \"time(); $this->show();\"
calls = \"time\"
red = [\"time\"]
count = 1
",
    );
    let expected = "Workflows: 2. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 1 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), success(expected));
}

#[test]
fn an_inherited_line_has_the_reasons_of_each_workflow() {
    let package = "<?php
trait Fast { protected function show() { return $this->ids->next(); } }
trait Slow { protected function show() { return $this->ids->last(); } }
";
    let app = workflows("$this->show();", "use Fast;", "use Slow;");
    let expected = "Order::run is undecided
    app.php:10 $this->show();
        calls Order::show
            Fast::show: the type is mixed
            Slow::show: the type is mixed
        app.php:10 calls Fast::show
        vendor/show/show.php:2 calls mixed::next: the type is mixed

Workflows: 2. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    let folder = Folder::with(&[("app.php", &app), ("vendor/show/show.php", package)]);
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn an_infected_method_is_infected_for_each_workflow() {
    let app = workflows(
        "$this->show();",
        "protected function show() { return 1; }",
        "protected function show() { return 2; }",
    );
    let expected = "Order::run is red
    app.php:7 $this->step($ids);
        calls Order::step
            Order::step

Workflows: 2. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    let folder = Folder::with(&[("app.php", &app)]);
    assert_eq!(folder.check_with("Order::step"), failure(expected));
}
