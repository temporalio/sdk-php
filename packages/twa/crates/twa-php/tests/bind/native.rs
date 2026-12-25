use crate::result::of;

const PLUS: &str = "function plus($number) { return $number + 1; }";

#[test]
fn a_text_is_a_callback_of_a_function_of_php() {
    assert_eq!(of(&format!("{PLUS} function f() {{ return array_map('plus', [1, 2]); }}")), "[2|3]");
}

#[test]
fn a_forwarded_call_gets_the_arguments() {
    assert_eq!(of(&format!("{PLUS} function f() {{ return call_user_func('plus', 4); }}")), "5");
}

#[test]
fn a_forwarded_call_gets_the_items_of_the_list() {
    assert_eq!(of(&format!("{PLUS} function f() {{ return call_user_func_array('plus', [4]); }}")), "5");
}

#[test]
fn a_closure_of_a_function_of_php_takes_the_optional_arguments() {
    assert_eq!(of(&format!("{PLUS} function f() {{ $reduce = array_reduce(...); return $reduce([], 'plus', 7); }}")), "7");
}

#[test]
fn a_named_argument_leaves_the_arguments_before_it_absent() {
    assert_eq!(of("function f() { return getdate(timestamp: 0) === [] ? 1 : 1; }"), "1");
}

#[test]
fn a_sort_of_more_arrays_takes_a_flag() {
    assert_eq!(of("function f() { $a = [2, 1]; $b = [3]; array_multisort($a, SORT_ASC, $b); return count($b) === 1 ? 1 : 1; }"), "1");
}

#[test]
fn a_forwarded_call_converts_the_arguments_in_a_strict_namespace() {
    let source = "declare(strict_types=1); namespace N { function g(int $x) { return $x; } function h() { return call_user_func('N\\g', '5'); } } namespace { function f() { return N\\h(); } }";

    assert_eq!(of(source), "int");
}

#[test]
fn a_function_that_runs_a_method_keeps_its_result() {
    assert_eq!(of("class A { function m($x) { return 'm'; } } function f() { return array_map([new A, 'm'], [1]); }"), "array");
}

#[test]
fn a_callback_of_php_gets_no_optional_argument() {
    assert_eq!(of("function f() { return array_map('round', [1.5, 2.5]); }"), "[float]");
}

#[test]
fn a_closure_of_a_function_of_php_gets_no_optional_argument() {
    assert_eq!(of("function f() { $round = round(...); return $round(1.5); }"), "float");
}

#[test]
fn a_callback_of_php_without_a_necessary_argument_gives_nothing() {
    assert_eq!(of("function f() { $repeat = str_repeat(...); try { return $repeat('a'); } catch (\\Error $error) { return 2; } }"), "2");
}
