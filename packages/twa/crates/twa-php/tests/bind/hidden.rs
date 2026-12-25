use crate::result::of;

fn unknown(source: &str) -> Vec<String> {
    of(source).split(", ").filter_map(|part| part.strip_prefix("unknown: ")).map(str::to_owned).collect()
}

#[test]
fn a_function_of_php_that_runs_a_method_of_the_project_is_named() {
    let bag = "class Bag implements Countable, JsonSerializable, IteratorAggregate {
        function count(): int { return 1; }
        function jsonSerialize(): mixed { return 1; }
        function getIterator(): Iterator { return new ArrayIterator([]); }
        function __toString(): string { return ''; }
    }";
    for (call, method) in [
        ("count(new Bag)", "count() runs Bag::count()"),
        ("json_encode(new Bag)", "json_encode() runs Bag::jsonSerialize()"),
        ("iterator_to_array(new Bag)", "iterator_to_array() runs Bag::getIterator()"),
        ("new LimitIterator(new IteratorIterator(new Bag))", "IteratorIterator::__construct() runs Bag::getIterator()"),
        ("strval(new Bag)", "strval() runs Bag::__toString()"),
        ("strlen(new Bag)", "strlen() runs Bag::__toString()"),
    ] {
        assert_eq!(unknown(&format!("{bag} function f() {{ return {call}; }}")), [method], "{call}");
    }
}

#[test]
fn a_method_of_php_that_runs_an_own_method_of_the_class_is_named() {
    let queue = "class Queue extends SplPriorityQueue { function compare($a, $b): int { return 1; } }";

    assert_eq!(unknown(&format!("{queue} function f() {{ (new Queue)->insert(1, 2); return 1; }}")), ["SplPriorityQueue::insert() runs Queue::compare()"]);
}

#[test]
fn a_random_generator_of_the_project_is_named() {
    let engine = "class Engine implements Random\\Engine { function generate(): string { return ''; } }";

    assert_eq!(
        unknown(&format!("{engine} function f() {{ return new Random\\Randomizer(new Engine); }}")),
        ["Random\\Randomizer::__construct() runs Engine::generate()"]
    );
}

#[test]
fn a_callback_in_the_options_of_a_filter_is_named() {
    assert_eq!(
        unknown("function f() { return filter_var('a', FILTER_CALLBACK, ['options' => 'uniqid']); }"),
        ["filter_var() runs the callback in the options"]
    );
    assert_eq!(unknown("function f() { return filter_var('a', FILTER_VALIDATE_INT); }"), Vec::<String>::new());
}

#[test]
fn an_object_that_runs_only_code_of_php_is_not_named() {
    assert_eq!(unknown("class Bag extends ArrayObject {} function f() { return count(new Bag); }"), Vec::<String>::new());
    assert_eq!(unknown("function f() { return iterator_to_array(new ArrayIterator([1])); }"), Vec::<String>::new());
}
