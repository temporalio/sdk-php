use super::Shelf;

fn printed(code: &str) -> String {
    let report = interpreter::run(format!("<?php {code}").as_bytes(), "/test.php", &Shelf::new());
    assert_eq!(report.unknown.map(|unknown| unknown.reason), None);

    String::from_utf8(report.printed).unwrap()
}

fn message_of(code: &str) -> String {
    printed(&format!("try {{ {code} }} catch (Error $error) {{ echo $error->getMessage(); }}"))
}

#[test]
fn class_of_the_property_opens_its_protected_property() {
    let classes = "class A { protected $a = 1; } class B extends A {} class C extends A { function run() { var_dump(get_class_vars('B')); } }";

    assert_eq!(printed(&format!("{classes} (new C)->run();")), "array(1) {\n  [\"a\"]=>\n  int(1)\n}\n");
}

#[test]
fn private_property_of_the_parent_exists_in_the_parent() {
    let classes = "class A { private $a = 1; function run() { return property_exists($this, 'a'); } } class B extends A {}";

    assert_eq!(printed(&format!("{classes} var_dump((new B)->run());")), "bool(true)\n");
}

#[test]
fn private_method_with_an_object_is_refused_for_its_visibility() {
    let classes = "class A { private function a() {} } class B extends A { function run() { call_user_func(['A', 'a']); } }";

    assert_eq!(
        message_of(&format!("{classes} (new B)->run();")),
        "call_user_func(): Argument #1 ($callback) must be a valid callback, cannot access private method A::a()"
    );
}

#[test]
fn abstract_method_is_refused_before_its_visibility() {
    assert_eq!(
        message_of("abstract class A { abstract protected function a(); } call_user_func(['A', 'a']);"),
        "call_user_func(): Argument #1 ($callback) must be a valid callback, cannot call abstract method A::a()"
    );
}

#[test]
fn absent_class_of_a_callback_loads_one_time() {
    let loader = "spl_autoload_register(function ($name) { echo $name, ' '; });";

    assert_eq!(
        message_of(&format!("{loader} call_user_func('No::a');")),
        "No call_user_func(): Argument #1 ($callback) must be a valid callback, class \"No\" not found"
    );
}

#[test]
fn callable_with_a_relative_class_is_unknown() {
    let classes = "class A { private function a() {} } class B extends A { function run() { @call_user_func([$this, 'parent::a']); } }";
    let report = interpreter::run(format!("<?php {classes} (new B)->run();").as_bytes(), "/test.php", &Shelf::new());

    assert_eq!(report.unknown.unwrap().reason, "a callable of an old form");
}

#[test]
fn private_constant_is_not_defined() {
    assert_eq!(printed("class A { private const B = 1; } var_dump(defined('A::B'));"), "bool(false)\n");
}

#[test]
fn relative_class_of_a_constant_needs_a_class() {
    assert_eq!(message_of("defined('self::A');"), "Cannot access \"self\" when no class scope is active");
}

#[test]
fn late_class_of_a_constant_is_found() {
    let classes = "class A { static function run() { var_dump(defined('static::C')); } } class B extends A { const C = 1; }";

    assert_eq!(printed(&format!("{classes} B::run();")), "bool(true)\n");
}

#[test]
fn word_true_is_a_constant() {
    assert_eq!(printed("var_dump(constant('TRUE'));"), "bool(true)\n");
}

#[test]
fn negative_limit_gives_no_frames() {
    assert_eq!(printed("function f() { var_dump(debug_backtrace(0, -1)); } f();"), "array(0) {\n}\n");
}

#[test]
fn frame_of_eval_has_no_arguments() {
    assert_eq!(
        printed("eval('var_dump(debug_backtrace());');"),
        "array(1) {\n  [0]=>\n  array(3) {\n    [\"file\"]=>\n    string(9) \"/test.php\"\n    [\"line\"]=>\n    int(1)\n    [\"function\"]=>\n    string(4) \"eval\"\n  }\n}\n"
    );
}

#[test]
fn closure_has_no_properties() {
    assert_eq!(printed("var_dump(get_object_vars(function () {}));"), "array(0) {\n}\n");
}

#[test]
fn name_of_an_absent_class_is_in_the_message() {
    assert_eq!(message_of("get_class_vars('No');"), "get_class_vars(): Argument #1 ($class) must be a valid class name, No given");
}

#[test]
fn reserved_alias_is_a_fatal_error() {
    assert_eq!(printed("class A {} class_alias('A', 'int');"), "\nFatal error: Cannot use \"int\" as a class alias as it is reserved in /test.php on line 1\n");
}

#[test]
fn alias_of_one_underscore_is_deprecated() {
    assert_eq!(printed("class A {} class_alias('A', '_');"), "\nDeprecated: Using \"_\" as a class alias is deprecated since 8.4 in /test.php on line 1\n");
}
