use super::kit::with_flow;
use super::{HEAD, lint, messages};

const HOLD: &str = "class Hold { function __destruct() { Workflow::upsertMemo(['a' => 1]); } }";
const FOUND: &str = "3: destructor Temporal\\Workflow::upsertMemo()";

fn run(name: &str, body: &str, classes: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run() {{\n{body} yield Workflow::timer(1); }} }}\n{classes}"))
}

#[test]
fn a_destructor_that_sends_a_command_is_found_at_the_new_object() {
    assert_eq!(run("destructor-new", "$hold = new Hold();", HOLD), [FOUND]);
}

#[test]
fn an_object_in_a_private_method_is_found() {
    let members = format!(
        "#[WorkflowMethod] function run() {{ $this->hold(); yield Workflow::timer(1); }} private function hold() {{\n$hold = new Hold(); }} }}\n{HOLD}"
    );

    assert_eq!(lint("destructor-private", &members), [FOUND]);
}

#[test]
fn a_command_in_another_class_is_found() {
    let classes = "class Hold { function __destruct() { (new Sender())->send(); } }\nclass Sender { function send() { Workflow::upsertMemo(['a' => 1]); } }";

    assert_eq!(run("destructor-class", "$hold = new Hold();", classes), [FOUND]);
}

#[test]
fn a_command_in_a_closure_that_the_object_keeps_is_found() {
    let classes = "class Hold { function __construct(private \\Closure $end) {} function __destruct() { ($this->end)(); } }";

    assert_eq!(
        run("destructor-closure", "$hold = new Hold(fn () => Workflow::executeActivity('a'));", classes),
        ["3: destructor Temporal\\Workflow::executeActivity()", "4: dropped promise Temporal\\Workflow::executeActivity()"]
    );
}

#[test]
fn a_destructor_without_a_command_is_permitted() {
    let own = "class Hold { private $own = 1; function __destruct() { $this->own = 2; } }";
    let log = "class Hold { function __destruct() { Workflow::getLogger()->info('a'); } }";

    assert_eq!(run("destructor-own", "$hold = new Hold();", own), [""; 0]);
    assert_eq!(run("destructor-log", "$hold = new Hold();", log), [""; 0]);
}

#[test]
fn a_method_that_the_workflow_calls_is_permitted() {
    let members =
        "#[WorkflowMethod] function run() {\n$hold = new Hold(); yield $hold->end(); } }\nclass Hold { function end() { return Workflow::timer(5); } }";

    assert_eq!(lint("destructor-method", members), [""; 0]);
}

#[test]
fn the_message_tells_to_call_a_method() {
    let flow = format!("{HEAD}#[WorkflowMethod] function run() {{ $hold = new Hold(); yield Workflow::timer(1); }} }}\n{HOLD}");

    assert_eq!(
        messages(&with_flow("destructor-message", &flow)),
        ["PHP decides when the destructor of this object sends the command. Move the command to a method and call the method in the workflow."]
    );
}
