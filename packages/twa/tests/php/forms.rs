use crate::project::colour_of;
use twa::graph::Colour::{self, Green, NotKnown, PossiblyRed, Red};

const CLASSES: &str = r"<?php
namespace App;

interface Clock { public function now(): int; }
final class SystemClock implements Clock { public function now(): int { return \time(); } }
final class FixedClock implements Clock { public function now(): int { return 5; } }
abstract class Base { protected function stamp(): int { return \time(); } }
trait Stamps { private function traitStamp(): int { return \time(); } }
final class Invokable { public function __invoke(): int { return \time(); } }
final class Magic
{
    public function __call(string $name, array $arguments): int { return \time(); }
    public static function __callStatic(string $name, array $arguments): int { return 5; }
}
class Created { public function __construct() { \time(); } }
final class Inherited extends Created {}
function helper(): int { return \time(); }
function each(callable $f): int { return $f(); }

final class Report extends Base
{
    use Stamps;

    public function __construct(private Clock $clock, private FixedClock $fixed, private \Closure $kept) {}
    private function make(): SystemClock { return new SystemClock(); }
    private static function tool(): int { return \time(); }
";

fn method(code: &str) -> Option<Colour> {
    let start = "function ".len() + code.find("function ").expect("the code is a method");
    let end = start + code[start..].find('(').expect("the method has parameters");
    colour_of(
        &format!("App\\Report::{}", &code[start..end]),
        &[("app.php", &format!("{CLASSES}{code}\n}}\n"))],
    )
}

#[test]
fn a_native_function() {
    assert_eq!(
        method(r"function redDirect() { return \time(); }"),
        Some(Red)
    );
}

#[test]
fn a_native_function_without_a_namespace() {
    assert_eq!(
        method(r"function redGlobal() { return time(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_an_interface() {
    assert_eq!(
        method(r"function redInterface() { return $this->clock->now(); }"),
        Some(PossiblyRed)
    );
}

#[test]
fn a_method_of_a_new_object() {
    assert_eq!(
        method(r"function redNew() { return (new SystemClock())->now(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_a_variable() {
    assert_eq!(
        method(r"function redVariable() { $c = new SystemClock(); return $c->now(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_a_returned_object() {
    assert_eq!(
        method(r"function redReturned() { return $this->make()->now(); }"),
        Some(Red)
    );
}

#[test]
fn an_inherited_method() {
    assert_eq!(
        method(r"function redInherited() { return $this->stamp(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_a_trait() {
    assert_eq!(
        method(r"function redTrait() { return $this->traitStamp(); }"),
        Some(Red)
    );
}

#[test]
fn a_function_of_the_project() {
    assert_eq!(
        method(r"function redFunction() { return helper(); }"),
        Some(Red)
    );
}

#[test]
fn a_static_method() {
    assert_eq!(
        method(r"function redStatic() { return self::tool(); }"),
        Some(Red)
    );
}

#[test]
fn a_closure_in_a_variable() {
    assert_eq!(
        method(r"function redClosure() { $f = fn() => \time(); return $f(); }"),
        Some(Red)
    );
}

#[test]
fn a_given_closure() {
    assert_eq!(
        method(r"function redGivenClosure($x) { return \array_map(fn($v) => \time(), $x); }"),
        Some(Red)
    );
}

#[test]
fn a_given_name() {
    assert_eq!(
        method(r"function redGivenName($x) { return \array_map('uniqid', $x); }"),
        Some(Red)
    );
}

#[test]
fn a_given_first_class_function() {
    assert_eq!(
        method(r"function redGivenFirstClass($x) { return \array_map(\uniqid(...), $x); }"),
        Some(Red)
    );
}

#[test]
fn a_given_method() {
    assert_eq!(
        method(r"function redGivenMethod($x) { return \array_map([$this, 'tool'], $x); }"),
        Some(Red)
    );
}

#[test]
fn a_given_name_of_a_static_method() {
    assert_eq!(
        method(r"function redGivenPair($x) { return \array_map([self::class, 'tool'], $x); }"),
        Some(Red)
    );
}

#[test]
fn a_given_function_with_the_name_of_the_parameter() {
    assert_eq!(
        method(r"function redNamed($x) { return \array_map(array: $x, callback: 'uniqid'); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_a_typed_parameter() {
    assert_eq!(
        method(r"function redTyped(SystemClock $c) { return $c->now(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_one_of_two_objects() {
    let code = r"function redIf(bool $b) { $c = $b ? new SystemClock() : new FixedClock(); return $c->now(); }";
    assert_eq!(method(code), Some(PossiblyRed));
}

#[test]
fn a_method_of_an_item() {
    let code = r"function redLoop() { foreach ([new SystemClock()] as $c) { return $c->now(); } return 0; }";
    assert_eq!(method(code), Some(Red));
}

#[test]
fn an_object_that_is_a_function() {
    assert_eq!(
        method(r"function redInvoke() { return (new Invokable())(); }"),
        Some(Red)
    );
}

#[test]
fn a_call_with_the_pipe_operator() {
    assert_eq!(
        method(r"function redPipe() { return 'a' |> \uniqid(...); }"),
        Some(Red)
    );
}

#[test]
fn a_method_that_only_the_magic_call_answers() {
    assert_eq!(
        method(r"function redMagic() { return (new Magic())->anything(); }"),
        Some(Red)
    );
}

#[test]
fn a_static_method_that_only_the_magic_call_answers() {
    assert_eq!(
        method(r"function greenMagic() { return Magic::anything(); }"),
        Some(Green)
    );
}

#[test]
fn an_inherited_constructor() {
    assert_eq!(
        method(r"function redConstructor() { return new Inherited(); }"),
        Some(Red)
    );
}

#[test]
fn a_method_of_a_final_class() {
    assert_eq!(
        method(r"function greenFixed() { return $this->fixed->now(); }"),
        Some(Green)
    );
}

#[test]
fn no_call() {
    assert_eq!(
        method(r"function greenSum() { return 1 + 1; }"),
        Some(Green)
    );
}

#[test]
fn a_closure_that_nobody_calls() {
    assert_eq!(
        method(r"function greenClosure() { return fn() => \time(); }"),
        Some(Green)
    );
}

#[test]
fn a_parameter_that_is_a_function() {
    assert_eq!(
        method(r"function greenCallable(callable $f) { return $f(); }"),
        Some(Green)
    );
}

#[test]
fn a_method_of_a_mixed_value() {
    assert_eq!(
        method(r"function unknownMixed($o) { return $o->now(); }"),
        Some(NotKnown)
    );
}

#[test]
fn a_method_with_a_name_from_a_variable() {
    assert_eq!(
        method(r"function unknownName(string $m) { return $this->$m(); }"),
        Some(NotKnown)
    );
}

#[test]
fn a_closure_from_a_property() {
    assert_eq!(
        method(r"function unknownKept() { return ($this->kept)(); }"),
        Some(NotKnown)
    );
}

#[test]
fn a_given_closure_from_a_property() {
    assert_eq!(
        method(r"function unknownGiven() { return each($this->kept); }"),
        Some(NotKnown)
    );
}

#[test]
fn a_parameter_with_a_new_value() {
    assert_eq!(
        method(r"function unknownNew(callable $f) { $f = $this->kept; return $f(); }"),
        Some(NotKnown)
    );
}
