use super::check;
use twa::graph::Colour::{Green, PossiblyRed, Red};

const CLASSES: &str = "
class RedText { public function __toString(): string { return uniqid(); } }
class GreenText { public function __toString(): string { return 'five'; } }
class Heir extends RedText {}
interface Label extends Stringable {}
final class RedLabel implements Label { public function __toString(): string { return uniqid(); } }
final class GreenLabel implements Label { public function __toString(): string { return 'five'; } }
function text(string $x) {}
function textOrObject(string|Stringable $x) {}
";

#[test]
fn an_object_becomes_a_text() {
    let code = "
function cast(RedText $o) { return (string) $o; }
function joined(RedText $o) { return 'a' . $o; }
function appended(RedText $o) { $x = 'a'; $x .= $o; return $x; }
function inside(RedText $o) { return \"a $o\"; }
function insideBraces(RedText $o) { return \"a {$o}\"; }
function document(RedText $o) { return <<<X
    a $o
    X; }
function echoed(RedText $o) { echo $o; }
function shown(RedText $o) { ?><?= $o ?><?php }
function compared(RedText $o) { return $o == 'a'; }
function native(RedText $o) { return strlen($o); }
function given(RedText $o) { text($o); }
function named(RedText $o) { text(x: $o); }
function items(RedText $o) { return implode(',', [$o]); }
function formatted(RedText $o) { return sprintf('%s', $o); }
function heir(Heir $o) { return \"$o\"; }
function closure(RedText $o) { return (function () use ($o) { return \"$o\"; })(); }
function optional(?RedText $o) { return \"$o\"; }
function both(Label $o) { return \"$o\"; }
function green(GreenText $o) { return \"$o\" . $o . implode(',', [$o]) . strlen($o); }
function plain(string $o) { return \"$o\" . $o . strlen($o); }
function kept(RedText $o) { textOrObject($o); }
function identical(RedText $o) { return $o === 'a'; }
function comparedObjects(RedText $o) { return $o == new RedText(); }
";
    let expected = [
        ("cast", Red),
        ("joined", Red),
        ("appended", Red),
        ("inside", Red),
        ("insideBraces", Red),
        ("document", Red),
        ("echoed", Red),
        ("shown", Red),
        ("compared", Red),
        ("native", Red),
        ("given", Red),
        ("named", Red),
        ("items", Red),
        ("formatted", Red),
        ("heir", Red),
        ("closure", Red),
        ("optional", PossiblyRed),
        ("both", PossiblyRed),
        ("green", Green),
        ("plain", Green),
        ("kept", Green),
        ("identical", Green),
        ("comparedObjects", Green),
    ];
    check(&format!("<?php{CLASSES}{code}"), &expected);
}

#[test]
fn a_file_with_strict_types_gives_no_object_to_a_text_parameter() {
    let code = "
function native(RedText $o) { return strlen($o); }
function given(RedText $o) { text($o); }
function cast(RedText $o) { return (string) $o; }
function items(RedText $o) { return implode(',', [$o]); }
";
    let expected = [
        ("native", Green),
        ("given", Green),
        ("cast", Red),
        ("items", Red),
    ];
    check(
        &format!("<?php\ndeclare(strict_types=1);{CLASSES}{code}"),
        &expected,
    );
}

#[test]
fn a_method_of_a_class_calls_the_text_of_its_own_object() {
    let code = "<?php
abstract class Page {
    public function show() { return \"$this\"; }
    abstract public function __toString(): string;
}
class RedPage extends Page { public function __toString(): string { return uniqid(); } }
class GreenPage extends Page { public function __toString(): string { return 'five'; } }
function any(Page $page) { return $page->show(); }
function red() { return (new RedPage())->show(); }
function green() { return (new GreenPage())->show(); }
";
    let expected = [("any", PossiblyRed), ("red", Red), ("green", Green)];
    check(code, &expected);
}
