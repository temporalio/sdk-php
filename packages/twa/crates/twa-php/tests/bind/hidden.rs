use crate::result::of;

fn unknown(source: &str) -> Vec<String> {
    of(source).split(", ").filter_map(|part| part.strip_prefix("unknown: ")).map(str::to_owned).collect()
}

const BAG: &str = "class Bag implements Countable, JsonSerializable, IteratorAggregate {
    function count(): int { return 3; }
    function jsonSerialize(): mixed { return 1; }
    function getIterator(): Iterator { return new ArrayIterator([]); }
    function __toString(): string { return 'bag'; }
}";

#[test]
fn a_function_of_php_runs_a_method_of_the_project() {
    for (call, result) in [
        ("count(new Bag)", "3"),
        ("json_encode(new Bag)", "false, text"),
        ("strval(new Bag)", "text"),
        ("strlen(new Bag)", "int"),
        ("'a ' . new Bag", "'a bag'"),
        ("(string) new Bag", "'bag'"),
        ("new Bag == 'bag'", "true"),
        ("new Bag == 'a'", "false"),
    ] {
        assert_eq!(of(&format!("{BAG} function f() {{ return {call}; }}")), result, "{call}");
    }
}

#[test]
fn a_property_with_the_type_of_a_text_takes_the_text_of_an_object() {
    let source = "class Box { public string $text; } function f() { $box = new Box; $box->text = new Bag; return $box->text; }";

    assert_eq!(of(&format!("{BAG} {source}")), "'bag'");
}

#[test]
fn a_constructor_of_php_that_keeps_an_object_of_the_project_is_named() {
    let call = "new LimitIterator(new IteratorIterator(new Bag))";

    assert_eq!(unknown(&format!("{BAG} function f() {{ return {call}; }}")), ["IteratorIterator::__construct() runs Bag::getIterator()"]);
}

#[test]
fn a_heap_of_the_project_names_only_the_step_of_a_loop() {
    let queue = "class Queue extends SplPriorityQueue { function compare($a, $b): int { return 1; } }";
    let named = |call: &str| unknown(&format!("{queue} function f() {{ (new Queue)->{call}; return 1; }}"));

    assert_eq!(named("insert(1, 2)"), Vec::<String>::new());
    assert_eq!(named("valid()"), Vec::<String>::new());
    assert_eq!(named("next()"), ["SplPriorityQueue::next() runs Queue::compare()"]);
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
