use super::check;
use twa::graph::Colour::{Green, PossiblyRed, Red};

#[test]
fn the_size_of_an_object() {
    let code = "<?php
interface Sized extends Countable {}
class RedBag implements Sized { public function count(): int { return time(); } }
class GreenBag implements Sized { public function count(): int { return 5; } }
class Heir extends RedBag {}
function red(RedBag $o) { return count($o); }
function redInherited(Heir $o) { return sizeof($o); }
function redClosure(RedBag $o) { return (fn() => count($o))(); }
function both(Sized $o) { return count($o); }
function green(GreenBag $o) { return count($o); }
function plain(array $o) { return count($o); }
";
    let expected = [
        ("red", Red),
        ("redInherited", Red),
        ("redClosure", Red),
        ("both", PossiblyRed),
        ("green", Green),
        ("plain", Green),
    ];
    check(code, &expected);
}

#[test]
fn the_json_of_an_object() {
    let code = "<?php
interface View extends JsonSerializable {}
class RedView implements View { public function jsonSerialize(): mixed { return time(); } }
class GreenView implements View { public function jsonSerialize(): mixed { return 5; } }
class Heir extends RedView {}
class Plain { public function jsonSerialize(): mixed { return time(); } }
function red(RedView $o) { return json_encode($o); }
function redItem(RedView $o) { return json_encode(['a' => [$o]]); }
function redInherited(Heir $o) { return json_encode($o); }
function redClosure(RedView $o) { return (fn() => json_encode($o))(); }
function both(View $o) { return json_encode($o); }
function green(GreenView $o) { return json_encode($o); }
function plain(Plain $o) { return json_encode($o); }
function text(string $o) { return json_encode($o); }
";
    let expected = [
        ("red", Red),
        ("redItem", Red),
        ("redInherited", Red),
        ("redClosure", Red),
        ("both", PossiblyRed),
        ("green", Green),
        ("plain", Green),
        ("text", Green),
    ];
    check(code, &expected);
}

#[test]
fn a_copy_of_an_object() {
    let code = "<?php
interface Copied {}
class RedCopy implements Copied { public function __clone() { time(); } }
class GreenCopy implements Copied { public function __clone() {} }
class Heir extends RedCopy {}
class Plain {}
class Own { private function __clone() { time(); } public function copy(): self { return clone $this; } }
function red(RedCopy $o) { return clone $o; }
function redInherited(Heir $o) { return clone $o; }
function redClosure(RedCopy $o) { return (fn() => clone $o)(); }
function redOwn(Own $o) { return $o->copy(); }
function both(Copied $o) { return clone $o; }
function green(GreenCopy $o) { return clone $o; }
function plain(Plain $o) { return clone $o; }
";
    let expected = [
        ("red", Red),
        ("redInherited", Red),
        ("redClosure", Red),
        ("redOwn", Red),
        ("both", PossiblyRed),
        ("green", Green),
        ("plain", Green),
    ];
    check(code, &expected);
}

#[test]
fn a_saved_object() {
    let code = "<?php
class RedState { public function __serialize(): array { return [time()]; } }
class GreenState { public function __serialize(): array { return []; } }
function red(RedState $o) { return serialize($o); }
function redItem(RedState $o) { return serialize([$o]); }
function green(GreenState $o) { return serialize($o); }
";
    let expected = [("red", Red), ("redItem", Red), ("green", Green)];
    check(code, &expected);
}

#[test]
fn an_enum_that_is_made_from_an_object() {
    let code = "<?php
enum Level: string { case Low = 'low'; }
class RedText { public function __toString(): string { return uniqid(); } }
function made(RedText $o) { return Level::from($o); }
function tried(RedText $o) { return Level::tryFrom($o); }
function cases() { return Level::cases(); }
";
    for _ in 0..12 {
        check(code, &[("made", Red), ("tried", Red), ("cases", Green)]);
    }
}
