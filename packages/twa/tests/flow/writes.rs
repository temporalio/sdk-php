use crate::tree::{run, tree};

#[test]
fn a_name_gets_a_value() {
    let code = "$z = $x;
$z = [a(), 5, ...$list, 'k' => $y];
$z = 5;
$z = $z2 = b();";
    let expected = "2 z = x
3 #0 a()
3 z = [#0, ...list, y]
4 z = _
5 #1 b()
5 z2 = #1
5 z = #1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_list_gets_one_more_item() {
    let code = "$list[] = a();
$list[b()] = c();
$list['a']['b'] = $x;
$x->next = a();
$x->next->next = b();";
    let expected = "2 #0 a()
2 list[] = #0
3 #1 b()
3 #2 c()
3 list[] = #2
4 list[] = x
5 #3 a()
5 x[] = #3
6 #4 b()
6 x[] = #4
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_change_of_a_name() {
    let code = "$x += a();
$x++;
--$x;
$x .= 'a';
unset($x, $list[0]);";
    let expected = "2 #0 a()
2 x = ?
3 x = _
4 x = _
5 x = _
6 x = _
6 list[] = _
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_sum_of_lists_has_the_items_of_both() {
    let code = "$z = [a()] + [b()];";
    let expected = "2 #0 a()
2 #1 b()
2 z = [...[#0], ...[#1]]
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_sum_with_a_type_that_is_not_known() {
    let code = "$z = $x + $y;
$z = 1 + strlen('a');
$z = [a()];
$z += [b()];
$i = 5;
$i += 2;
$i -= $x;";
    let expected = "2 z = ?
3 #0 strlen(_)
3 z = _
4 #1 a()
4 z = [#1]
5 #2 b()
5 z = [...z, ...[#2]]
6 i = _
7 i = _
8 i = _
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_list_on_the_left_side() {
    let code = "[$p, [$q], 'k' => $list[a()]] = b();
list(, $p) = $x;";
    let expected = "2 #1 b()
2 p = #1[]
2 q = #1[][]
2 #0 a()
2 list[] = #1[]
3 p = x[]
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_item_of_a_name() {
    let code = "$z = $list[0];
$z = $x->next->next;
$z = a()['k'];";
    let expected = "2 z = list[]
3 z = x[][]
4 #0 a()
4 z = #0[]
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_reference_gives_one_value_two_names() {
    let code = "$z = &$x;";
    let expected = "2 not known: a reference gives one value two names
2 z = ?
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_static_and_a_global_name_are_not_known() {
    let code = "static $s = 5;
global $g;";
    let expected = "2 s = ?
3 g = ?
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_name_that_the_code_does_not_tell() {
    let code = "$$x = a();
$z = $$y;
a()->next = b();";
    let expected = "2 #0 a()
2 not known: the name of the variable is not known
3 z = ?
4 #1 a()
4 #2 b()
4 not known: the code changes a value that has no name
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_name_is_not_known_after_a_reference() {
    let code = "preg_match('/a/', $x, $found);
sort($list);
array_push($list, a());";
    let expected = "2 #0 preg_match(_, x, found)
2 found = ?
3 #1 sort(list)
3 list = [...list]
4 #3 a()
4 #2 array_push(list, #3)
4 list = [...list, #3]
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_object_that_acts_as_a_list_is_read_before_the_question() {
    let code = "$items = new Items();
$items[a()] ??= b();
$items[a()] .= b();";
    let expected = "2 #0 Items::__construct()
2 items = #0
3 #4 a()
3 #1 Items::offsetExists()
3 #2 Items::offsetGet()
3 if not `$items[a()] === null` <items, #1, #2, #3, #4>
else
  3 #5 b()
  3 #3 Items::offsetSet()
  3 items[] = #5
4 #8 a()
4 #9 b()
4 #6 Items::offsetGet()
4 #7 Items::offsetSet()
4 items[] = _
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_magic_property_is_read_after_the_new_value() {
    let code = "<?php
class Magic { public function __get($name) { return []; } }
function change(Magic $magic) { $magic->list[a()] = b(); }
";
    let expected = "3 #1 a()
3 #2 b()
3 #0 Magic::__get()
3 magic[] = #2
";
    assert_eq!(tree("change", code), expected);
}

const STATE: &str = "<?php
class State {
    protected static $all = [];
    public $name { get => a($this->name); set => b($value); }
    public function run($key) {
        self::$all[] = a();
        static::$all = [];
        $this->next['k'] = b();
        $this->$key = 5;
        return self::$all;
    }
}
final class Special extends State {
    public function more() { $x = parent::$all; $this->name ??= a(); }
}
";

#[test]
fn a_static_name_has_its_class() {
    let expected = "6 #0 a()
6 State::all[] = #0
7 State::all = []
8 #1 b()
8 this.next[] = #1
9 not known: the name of the property is not known
10 return State::all <State::all>
";
    assert_eq!(tree("State::run", STATE), expected);
}

#[test]
fn a_static_name_of_a_parent_has_the_class_that_declares_it() {
    let expected = "14 x = State::all
14 #0 Special::__isset()
14 #1 Special::__get()
14 if not `$this->name === null` <this.name, #0, #1, #2>
else
  14 #3 a()
  14 #2 Special::__set()
  14 this.name = #3
";
    assert_eq!(tree("Special::more", STATE), expected);
}

#[test]
fn a_hook_that_reads_gives_a_value() {
    let expected = "4 #0 a(this.name)\n4 return #0 <this.name, #0>\n";
    assert_eq!(tree("State::$name::get", STATE), expected);
}

#[test]
fn a_hook_that_writes_changes_its_property() {
    let expected = "4 #0 b(value)\n4 this.name = #0\n";
    assert_eq!(tree("State::$name::set", STATE), expected);
}
