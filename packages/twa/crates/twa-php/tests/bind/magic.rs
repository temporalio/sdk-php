use crate::result::of;

const SHELF: &str = "class Shelf implements ArrayAccess {
    public $seen;
    function offsetExists(mixed $key): bool { return $key !== 'none'; }
    function offsetGet(mixed $key): mixed { return $key === 'list' ? ['a' => 1] : $key; }
    function offsetSet(mixed $key, mixed $value): void { $this->seen = [$key, $value]; }
    function offsetUnset(mixed $key): void { $this->seen = $key; }
}";
const ORDER: &str = "class Order {
    public $seen;
    private $hidden = 1;
    function __isset($name) { return $name !== 'none'; }
    function __get($name) { return $name; }
    function __set($name, $value) { $this->seen = [$name, $value]; }
    function __unset($name) { $this->seen = $name; }
    function __call($name, $given) { return [$name, $given]; }
    static function __callStatic($name, $given) { return [$name, $given]; }
}";

#[track_caller]
fn check(class: &str, body: &str, result: &str) {
    assert_eq!(of(&format!("{class} function f() {{ {body} }}")), result, "{body}");
}

#[test]
fn an_item_of_an_object_is_the_result_of_the_method() {
    for (body, result) in [
        ("return (new Shelf)['a'];", "'a'"),
        ("return (new Shelf)['list']['a'];", "1"),
        ("return (new Shelf)['a'] ?? 'b';", "'a'"),
        ("return (new Shelf)['none'] ?? 'b';", "'b'"),
        ("$shelf = new Shelf; return isset($shelf['a']);", "true"),
        ("$shelf = new Shelf; return isset($shelf['none']['a']);", "false"),
        ("$shelf = new Shelf; return empty($shelf['a']);", "false"),
        ("$shelf = new Shelf; return empty($shelf['none']);", "true"),
        ("['a' => $a] = new Shelf; return $a;", "'a'"),
    ] {
        check(SHELF, body, result);
    }
}

#[test]
fn a_change_of_an_item_runs_the_method() {
    for (body, result) in [
        ("$shelf['a'] = 1;", "null, ['a', 1]"),
        ("$shelf[] = 1;", "null, [null, 1]"),
        ("unset($shelf['a']);", "null, 'a'"),
        ("$shelf['a'] .= 'b';", "null, ['a', 'ab']"),
        ("$shelf['list']['a'] = 2;", "null"),
    ] {
        check(SHELF, &format!("$shelf = new Shelf; {body} return $shelf->seen;"), result);
    }
}

#[test]
fn a_property_that_is_absent_or_hidden_is_the_result_of_the_method() {
    for (body, result) in [
        ("return (new Order)->other;", "'other'"),
        ("return (new Order)->hidden;", "'hidden'"),
        ("return (new Order)->other ?? 1;", "'other'"),
        ("return (new Order)->none ?? 1;", "1"),
        ("$order = new Order; return isset($order->hidden);", "true"),
        ("$order = new Order; return empty($order->none);", "true"),
        ("$order = new Order; $order->other = 1; return $order->seen;", "null, ['other', 1]"),
        ("$order = new Order; unset($order->other); return $order->seen;", "null, 'other'"),
    ] {
        check(ORDER, body, result);
    }
}

#[test]
fn a_getter_without_a_test_answers_only_for_a_value() {
    let class = "class Order { function __get($name) { return $name; } }";

    check(class, "return isset((new Order)->other);", "false");
    check(class, "return empty((new Order)->other);", "true");
    check(class, "return (new Order)->other ?? 1;", "'other'");
}

#[test]
fn a_method_that_is_absent_is_a_call_of_the_common_method() {
    check(ORDER, "return (new Order)->other(1);", "['other', [1]]");
    check(ORDER, "return Order::other(1);", "['other', [1]]");
}
