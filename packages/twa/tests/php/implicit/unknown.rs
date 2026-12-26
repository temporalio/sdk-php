use super::check;
use twa::graph::Colour::{Green, NotKnown};

#[test]
fn a_mixed_value_calls_nothing() {
    let code = "<?php
class RedText { public function __toString(): string { return uniqid(); } }
function run($o) {
    foreach ($o as $x) {}
    $o->a = clone $o;
    return \"$o\" . $o . $o['a'] . $o->a . count($o) . json_encode($o);
}
";
    check(code, &[("run", Green)]);
}

#[test]
fn a_class_that_is_not_in_the_project_is_not_known() {
    let code = "<?php
function text(Absent $o) { return \"$o\"; }
function offset(Absent $o) { return $o['a']; }
function walk(Absent $o) { foreach ($o as $x) {} }
function size(Absent $o) { return count($o); }
function property(Absent $o) { return $o->a; }
function copy_(Absent $o) { return clone $o; }
function json(Absent $o) { return json_encode($o); }
";
    let expected = [
        ("text", NotKnown),
        ("offset", NotKnown),
        ("walk", NotKnown),
        ("size", NotKnown),
        ("property", Green),
        ("copy_", Green),
        ("json", Green),
    ];
    check(code, &expected);
}
