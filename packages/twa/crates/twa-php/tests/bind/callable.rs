use crate::result::of;

const CLASS: &str =
    "class A { public $x = 1; function m($y) { return $this->x + $y; } static function s($y) { return $y; } function __invoke($y) { return $y * 2; } }";

fn called(value: &str) -> String {
    of(&format!("{CLASS} function g($y) {{ return $y; }} function f() {{ $call = {value}; return $call(4); }}"))
}

#[test]
fn a_text_names_a_function() {
    assert_eq!(called("'g'"), "4");
}

#[test]
fn a_text_names_a_function_of_php() {
    assert_eq!(called("'is_int'"), "true");
}

#[test]
fn a_text_names_a_static_method() {
    assert_eq!(called("'A::s'"), "4");
}

#[test]
fn a_pair_names_a_static_method() {
    assert_eq!(called("['A', 's']"), "4");
}

#[test]
fn a_pair_names_a_method_of_an_object() {
    assert_eq!(called("[new A, 'm']"), "5");
}

#[test]
fn an_object_is_a_callable() {
    assert_eq!(called("new A"), "8");
}

#[test]
fn a_function_gives_a_closure() {
    assert_eq!(called("g(...)"), "4");
}

#[test]
fn a_method_gives_a_closure() {
    assert_eq!(called("(new A)->m(...)"), "5");
}

#[test]
fn an_open_text_is_unknown() {
    assert_eq!(of("function f() { $call = php_uname(); $call(); return 1; }"), "1, unknown: a callable value that is not known");
}

#[test]
fn a_method_of_a_text_does_not_call_the_function_with_its_name() {
    assert_eq!(of("function g() { return 1; } function f() { try { return 'g'->h(); } catch (Error $e) { return 2; } }"), "2");
}

#[test]
fn the_last_two_arguments_can_be_callbacks() {
    let source = "function f() { return array_udiff_uassoc([1], [2], 'g', fn () => second()); } function g() { return first(); }";

    assert_eq!(of(source), "[1], unknown: the function first, unknown: the function second");
}

#[test]
fn a_method_with_two_forms_does_not_close_its_class() {
    assert_eq!(of("function f() { return IntlCalendar::getNow(); }"), "float");
}
