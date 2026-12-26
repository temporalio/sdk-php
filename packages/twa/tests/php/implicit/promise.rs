use super::check;
use twa::graph::Colour::{Green, PossiblyRed, Red};

const CLASSES: &str = "<?php
abstract class Red implements ArrayAccess, Countable, JsonSerializable, Stringable {
    public function offsetExists(mixed $k): bool { return time() === 1; }
    public function offsetGet(mixed $k): mixed { return time(); }
    public function offsetSet(mixed $k, mixed $v): void { time(); }
    public function offsetUnset(mixed $k): void { time(); }
    public function count(): int { return time(); }
    public function jsonSerialize(): mixed { return time(); }
    public function __toString(): string { return uniqid(); }
    public function __get(string $name): mixed { return time(); }
    public function __clone() { time(); }
}
class RedWalk extends Red implements Iterator {
    public function rewind(): void { time(); }
    public function valid(): bool { return time() === 1; }
    public function current(): mixed { return time(); }
    public function key(): mixed { return time(); }
    public function next(): void { time(); }
}
class RedList extends Red implements IteratorAggregate {
    public function getIterator(): Generator { yield time(); }
}
";

#[test]
fn an_interface_that_only_promises_calls_nothing() {
    let code = "
function text(Stringable $o) { return \"$o\"; }
function textOrString(string|Stringable $o) { return (string) $o; }
function offset(ArrayAccess $o) { unset($o['a']); return $o['a']; }
function offsetOrArray(array|ArrayAccess $o) { return $o['a']; }
function offsetOfMixed($o) { return isset($o['a']['b']) ? $o['a']['b'] : null; }
function walk(Traversable $o) { foreach ($o as $x) {} }
function walkIterator(Iterator $o) { return iterator_to_array($o); }
function walkAggregate(IteratorAggregate $o) { yield from $o; }
function size(array|Countable $o) { return count($o); }
function json(?JsonSerializable $o) { return json_encode($o); }
function both(Traversable&Countable $o) { foreach ($o as $x) {} return count($o); }
function property(Stringable $o) { return $o->absent; }
function copied(Stringable $o) { return clone $o; }
";
    let names = [
        "text",
        "textOrString",
        "offset",
        "offsetOrArray",
        "offsetOfMixed",
        "walk",
        "walkIterator",
        "walkAggregate",
        "size",
        "json",
        "both",
        "property",
        "copied",
    ];
    check(
        &format!("{CLASSES}{code}"),
        &names.map(|name| (name, Green)),
    );
}

#[test]
fn a_class_beside_the_promise_calls_its_method() {
    let code = "
interface Label extends Stringable {}
class RedLabel implements Label { public function __toString(): string { return uniqid(); } }
class GreenLabel implements Label { public function __toString(): string { return ''; } }
function known(RedList $o) { return \"$o\"; }
function union(RedList|Stringable $o) { return \"$o\"; }
function intersection(Red&Traversable $o) { return count($o); }
function own(Label $o) { return \"$o\"; }
";
    let expected = [
        ("known", Red),
        ("union", PossiblyRed),
        ("intersection", Red),
        ("own", PossiblyRed),
    ];
    check(&format!("{CLASSES}{code}"), &expected);
}
