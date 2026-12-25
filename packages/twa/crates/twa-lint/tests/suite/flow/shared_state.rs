use super::lint;

#[test]
fn a_static_property_is_shared() {
    let members = "private static int $count = 0; #[WorkflowMethod] function run() {\nreturn self::$count++; } }";

    assert_eq!(lint("static-property", members), ["3: shared state Greetings\\Flow\\Flow::$count"]);
}

const VARIABLE: [&str; 1] = ["3: shared state static $old"];
const PROPERTY: [&str; 1] = ["3: shared state Greetings\\Flow\\Flow::$old"];

fn of_a_variable(name: &str, body: &str) -> Vec<String> {
    let run = "#[WorkflowMethod] function run($code) { if ($this->isNew($code)) { yield Workflow::timer(1); } }";

    lint(name, &format!("{run}\nfunction isNew($code) {{ {body} }} }}"))
}

fn of_a_property(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("private static ?array $old = null; const CODES = ['a', 'b'];\n#[WorkflowMethod] function run($code) {{ {body} }} }}"))
}

#[test]
fn a_static_variable_that_keeps_one_constant_is_permitted() {
    let filled = "$old ??= array_fill_keys(['a', 'b'], true); return !isset($old[$code]);";
    let asked = "if ($old === null) { $old = ['a' => 1]; } return !isset($old[$code]);";

    assert_eq!(of_a_variable("shared-constant", &format!("static $old = null; {filled}")), [""; 0]);
    assert_eq!(of_a_variable("shared-asked", &format!("static $old = null; {asked}")), [""; 0]);
    assert_eq!(of_a_variable("shared-only-start", "static $old = ['a' => 1]; return !isset($old[$code]);"), [""; 0]);
}

#[test]
fn a_static_property_that_keeps_one_constant_is_permitted() {
    let filled = "self::$old ??= array_flip(self::CODES); if (isset(self::$old[$code])) { yield Workflow::timer(1); }";
    let given = "if (isset(self::old()[$code])) { yield Workflow::timer(1); } } static function old() { return self::$old ??= array_flip(self::CODES);";
    let later = "if (self::$old === null) { self::$old = ['a' => 1]; } yield Workflow::timer(1); if (isset(self::$old[$code])) { yield Workflow::timer(2); }";
    let returned = "if (isset(self::old()[$code])) { yield Workflow::timer(1); } } static function old() { if (!isset(self::$old)) { self::$old = ['a' => 1]; } return self::$old;";
    let early = "if (isset(self::old()[$code])) { yield Workflow::timer(1); } } static function old() { if (self::$old !== null) { return self::$old; } self::$old = ['a' => 1]; return self::$old;";

    assert_eq!(of_a_property("shared-property-early", early), [""; 0]);
    assert_eq!(of_a_property("shared-property-constant", filled), [""; 0]);
    assert_eq!(of_a_property("shared-property-later", later), [""; 0]);
    assert_eq!(of_a_property("shared-property-returned", returned), [""; 0]);
    assert_eq!(of_a_property("shared-property-given", given), [""; 0]);
}

#[test]
fn a_command_after_the_question_of_a_first_use_is_found() {
    let warm = "if (self::$old === null) {\nself::$old = ['a']; yield Workflow::executeActivity('warm'); }";
    let after = "$isFirst = self::$old === null;\nself::$old = ['a']; if ($isFirst) { yield Workflow::timer(1); }";
    let count = "$count = 0; if (self::$old === null) {\nself::$old = ['a']; $count = strlen('a'); } yield Workflow::timer($count);";
    let other = "if (self::$old === null) {\nself::$old = ['a']; $this->isWarm = true; }";
    let found = |name: &str, body: &str| of_a_property(name, body);

    assert_eq!(found("shared-warm", warm), ["4: shared state Greetings\\Flow\\Flow::$old"]);
    assert_eq!(found("shared-after", after), ["4: shared state Greetings\\Flow\\Flow::$old"]);
    assert_eq!(found("shared-count", count), ["4: shared state Greetings\\Flow\\Flow::$old"]);
    assert_eq!(found("shared-other", other), ["4: shared state Greetings\\Flow\\Flow::$old"]);
}

#[test]
fn a_result_of_the_question_of_a_first_use_is_found() {
    assert_eq!(of_a_variable("shared-result", "static $old = null; $isFirst = $old === null; $old = true; return $isFirst;"), VARIABLE);
    assert_eq!(of_a_variable("shared-early", "static $old = null; if ($old === null) { $old = true; return true; } return false;"), VARIABLE);
    assert_eq!(of_a_variable("shared-other-end", "static $old = null; if ($old !== null) { return $old; } $old = true; return false;"), VARIABLE);
    assert_eq!(of_a_property("shared-end", "if (self::$old === null) { self::$old = ['a']; return 1; } return 2;"), PROPERTY);
}

#[test]
fn a_shared_value_that_is_not_one_constant_is_found() {
    assert_eq!(of_a_variable("shared-given", "static $old = null; $old ??= [$code]; return !isset($old[0]);"), VARIABLE);
    assert_eq!(of_a_variable("shared-two", "static $old = null; if ($code) { $old = 1; } else { $old = 2; } return $old === 1;"), VARIABLE);
    assert_eq!(of_a_variable("shared-list", "static $old = []; $old[$code] = true; return isset($old['a']);"), VARIABLE);
    assert_eq!(of_a_variable("shared-reset", "static $old = null; $old ??= ['a']; if ($code) { $old = null; } return isset($old[0]);"), VARIABLE);
    assert_eq!(of_a_variable("shared-object", "static $old = null; $old ??= new \\ArrayObject(); return count($old) > 1;"), VARIABLE);
    assert_eq!(of_a_variable("shared-lent", "static $old = null; $old ??= ['a']; sort($old); return !isset($old[$code]);"), VARIABLE);
    assert_eq!(of_a_variable("shared-reference", "static $old = null; $old ??= ['a']; $b = &$old; $b[] = $code; return !isset($old[1]);"), VARIABLE);
}

#[test]
fn a_shared_value_with_a_writer_that_the_workflow_does_not_reach_is_found() {
    let body = "self::$old ??= ['a']; if (isset(self::$old[$code])) { yield Workflow::timer(1); } } static function grow($code) { self::$old[] = $code;";

    let sorted = "self::$old ??= ['a']; if (isset(self::$old[$code])) { yield Workflow::timer(1); } } static function sorted() { sort(self::$old);";

    assert_eq!(of_a_property("shared-writer", body), PROPERTY);
    assert_eq!(of_a_property("shared-sorted", sorted), PROPERTY);
}
