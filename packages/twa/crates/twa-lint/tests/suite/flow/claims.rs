use super::lint;

const CLOCK: &str = "class Clock { function now() { return time(); } static function made() { return new Clock; } function size() { return $this->size; } public $size; function other() { return new Clock; } }";

fn flow(name: &str, members: &str, body: &str) -> Vec<String> {
    lint(&format!("claim-{name}"), &format!("#[WorkflowMethod] function run() {{ {body} }} }}\n{CLOCK}\n{members}"))
}

#[test]
fn a_method_of_a_comment_gives_an_object() {
    let own = "/** @method static Clock clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("method", own, "return Own::clock()->now();"), ["3: wall clock time() through the comment @method clock at src/Flow.php:4"]);
}

#[test]
fn an_object_of_code_that_a_claim_reaches_has_the_claim() {
    let own = "/** @method static Clock clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("reached", own, "return Own::clock()->other()->now();"), ["3: wall clock time() through the comment @method clock at src/Flow.php:4"]);
}

#[test]
fn a_result_of_an_abstract_method_has_the_type_of_the_comment() {
    let own = "interface Own { /** @return ?Clock the clock */ function clock(); }";

    assert_eq!(
        flow("result", own, "return $this->own(absent())->clock()->now(); } function own(Own $own) { return $own;"),
        ["3: wall clock time() through the comment @return clock at src/Flow.php:4"]
    );
}

#[test]
fn a_name_of_a_template_gives_no_object() {
    let own = "/** @template Clock\n * @method static Clock clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("template", own, "return Own::clock()->now();"), [""; 0]);
}

#[test]
fn a_call_beside_a_claim_is_certain() {
    let own = "/** @method static Clock clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("beside", own, "Own::clock(); return Clock::made()->now();"), ["3: wall clock time()"]);
}

#[test]
fn a_type_of_php_wins_over_a_comment() {
    let own = "interface Own { /** @return Clock */ function clock(): object; }";

    assert_eq!(flow("native", own, "return $this->own(absent())->clock()->now(); } function own(Own $own) { return $own;"), [""; 0]);
}

#[test]
fn an_object_of_a_claim_keeps_what_it_depends_on() {
    let own = "/** @method static Clock clock($size) */ class Own { static function __callStatic($name, $given) { return absent($given); } }";
    let body = "if (Own::clock(getenv('A'))->size()) { yield Workflow::timer(5); }";

    assert_eq!(flow("depends", own, body), ["2: environment getenv() through the function Greetings\\Flow\\absent"]);
}

#[test]
fn a_comment_of_a_class_above_gives_an_object() {
    let own =
        "class Own extends Above {}\n/** @method static Clock clock() */ class Above { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("above", own, "return Own::clock()->now();"), ["3: wall clock time() through the comment @method clock at src/Flow.php:5"]);
}

#[test]
fn a_generic_type_gives_its_outer_class() {
    let own = "/** @method static Clock<int> clock() */ class Own { static function __callStatic($name, $given) { return absent(); } }";

    assert_eq!(flow("generic", own, "return Own::clock()->now();"), ["3: wall clock time() through the comment @method clock at src/Flow.php:4"]);
}
