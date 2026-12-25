use crate::result::of;

const ITERATOR: &str = "class I implements Iterator { private $n = 0; function current(): mixed { return 'c'; } function key(): mixed { return 'k'; } function next(): void { $this->n++; } function rewind(): void {} function valid(): bool { return $this->n < 2; } }";

#[test]
fn an_array_gives_its_items_and_keys() {
    assert_eq!(of("function f() { $r = null; foreach (['a' => 1, 'b' => 2] as $k => $v) { $r = $v; } return $r; }"), "null, 1, 2");
}

#[test]
fn an_empty_array_does_not_run_the_body() {
    assert_eq!(of("function f() { foreach ([] as $v) { return $v; } return 2; }"), "2");
}

#[test]
fn an_iterator_runs_its_methods() {
    assert_eq!(of(&format!("{ITERATOR} function f() {{ foreach (new I as $k => $v) {{ return [$k, $v]; }} return 2; }}")), "['k', 'c']");
}

#[test]
fn an_aggregate_gives_its_iterator() {
    assert_eq!(
        of(&format!(
            "{ITERATOR} class A implements IteratorAggregate {{ function getIterator(): Iterator {{ return new I; }} }} function f() {{ foreach (new A as $k => $v) {{ return [$k, $v]; }} return 2; }}"
        )),
        "['k', 'c']"
    );
}

#[test]
fn a_reference_changes_the_array() {
    assert_eq!(of("function f() { $a = [1]; foreach ($a as &$v) { $v = 'x'; } unset($v); return $a[0]; }"), "1, 'x'");
}

#[test]
fn a_loop_over_properties_is_unknown() {
    assert_eq!(
        of("class A { public $x = 1; } function f() { foreach (new A as $v) { return 1; } return 2; }"),
        "1, 2, unknown: Iterator::current(): the class of the object decides, unknown: Iterator::valid(): the class of the object decides, unknown: a loop over the properties of an object"
    );
}

#[test]
fn a_value_that_is_no_array_has_no_items() {
    assert_eq!(of("function f() { foreach (null as $v) { return 1; } return 2; }"), "2");
}

#[test]
fn a_generator_runs_its_body() {
    assert_eq!(of("function g() { yield 1; } function f() { foreach (g() as $v) { return 1; } return 2; }"), "1, 2");
}

#[test]
fn a_loop_by_reference_goes_on_after_the_current_item_is_removed() {
    assert_eq!(
        of("function f() { $a = [1, 2, 3]; $r = null; foreach ($a as $k => &$v) { $r = $v; if ($k === 0) { unset($a[$k]); } } return $r; }"),
        "null, 1, 2, 3"
    );
}

#[test]
fn a_loop_over_unknown_data_gives_unknown_items() {
    let not_known = ["Iterator::current", "Iterator::rewind", "Iterator::valid", "IteratorAggregate::getIterator"];
    let not_known = not_known.map(|name| format!("unknown: {name}(): the class of the object decides")).join(", ");
    let found = of("function f() { foreach (json_decode('') as $v) { return $v; } return 2; }");

    assert_eq!(found, format!("null, false, true, int, float, text, array, object, closure, {not_known}"));
}

#[test]
fn a_loop_over_an_aggregate_without_an_iterator_raises() {
    let class = "class A implements IteratorAggregate { #[ReturnTypeWillChange] public function getIterator() { return new stdClass; } }";
    let body = "try { foreach (new A as $v) { return 1; } } catch (Exception $e) { return get_class($e); } return 2;";

    assert_eq!(of(&format!("{class} function f() {{ {body} }}")), "text");
}

#[test]
fn a_loop_over_a_collection_of_php_needs_no_code_of_the_project() {
    assert_eq!(of("function f() { foreach (new WeakMap as $value) { return 1; } return 2; }"), "1, 2");
    assert_eq!(of("function f() { foreach (new SplFixedArray(2) as $value) { return 1; } return 2; }"), "1, 2");
}

#[test]
fn an_object_is_a_key_of_a_weak_map() {
    assert_eq!(
        of("function f() { $map = new WeakMap; $map[new stdClass] = 1; return $map; }"),
        "new WeakMap, unknown: an item of a value that can be an object"
    );
}
