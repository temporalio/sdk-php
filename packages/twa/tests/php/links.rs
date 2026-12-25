use crate::project::{colour_of, colours};
use twa::graph::Colour::{Green, NotKnown, PossiblyRed, Red};

#[test]
fn a_call_at_the_top_level_belongs_to_the_file() {
    let files = [
        ("index.php", "<?php\necho time();\n"),
        (
            "other.php",
            "<?php\nfunction five() { return 5; }\nfive();\n",
        ),
    ];
    let expected = [("index.php", Red), ("other.php", Green), ("five", Green)];
    assert_eq!(
        colours(&files),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}

#[test]
fn a_closure_in_a_closure_is_a_function_of_its_own() {
    let code = "<?php
function outer(array $x): array {
    return array_map(function ($v) {
        $inner = fn() => time();
        return 5;
    }, $x);
}
";
    let expected = [
        ("outer", Green),
        ("{closure:outer:3}", Green),
        ("{closure:{closure:outer:3}:4}", Red),
    ];
    assert_eq!(
        colours(&[("app.php", code)]),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}

#[test]
fn a_closure_calls_the_parameter_that_it_captures() {
    let code = "<?php
function wrap(callable $f, array $x) { return array_map(function ($v) use ($f) { return $f(); }, $x); }
function short(callable $f, array $x) { return array_map(fn($v) => $f(), $x); }
function red() { return wrap('time', []); }
function redShort() { return short('time', []); }
function green() { return wrap(fn() => 5, []); }
";
    let expected = [
        ("wrap", Green),
        ("{closure:wrap:2}", Green),
        ("short", Green),
        ("{closure:short:3}", Green),
        ("red", Red),
        ("redShort", Red),
        ("green", Green),
        ("{closure:green:6}", Green),
    ];
    assert_eq!(
        colours(&[("app.php", code)]),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}

#[test]
fn a_default_value_of_a_parameter_is_one_more_target() {
    let code = "<?php
function run(?callable $f = null) { $f ??= fn() => time(); return $f(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(PossiblyRed));
}

#[test]
fn a_given_null_beside_a_red_function_is_not_a_proof() {
    let code = "<?php
function each(?callable $f) { if ($f) { $f(); } }
function run(bool $x) { each($x ? 'time' : null); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(PossiblyRed));
}

#[test]
fn an_interface_with_only_red_implementations_is_a_proof() {
    let code = "<?php
interface Clock { public function now(); }
class Seconds implements Clock { public function now() { return time(); } }
class Unique implements Clock { public function now() { return uniqid(); } }
function run(Clock $clock) { return $clock->now(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_call_goes_through_a_package() {
    let package = "<?php
namespace Package;
final class Items {
    public function __construct(private array $items) {}
    public function each(callable $f): array { return $this->apply($f); }
    public function stamp(): int { return time(); }
    private function apply(callable $f): array { return array_map($f, $this->items); }
}
";
    let code = "<?php
use Package\\Items;
function redGiven(Items $items) { return $items->each(fn() => time()); }
function redInside(Items $items) { return $items->stamp(); }
function greenGiven(Items $items) { return $items->each(fn() => 5); }
";
    let expected = [
        ("redGiven", Red),
        ("{closure:redGiven:3}", Red),
        ("redInside", Red),
        ("greenGiven", Green),
        ("{closure:greenGiven:5}", Green),
    ];
    let files = [("app.php", code), ("vendor/package/Items.php", package)];
    assert_eq!(
        colours(&files),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}

#[test]
fn a_class_that_is_not_in_the_project_is_not_known() {
    let code = "<?php
function run(Absent\\Client $client) { return $client->send(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(NotKnown));
}

#[test]
fn an_override_in_a_descendant_is_a_target() {
    let code = "<?php
class Base { public function run() { return $this->step(); } protected function step() { return 5; } }
class Child extends Base { protected function step() { return time(); } }
";
    assert_eq!(
        colour_of("Base::run", &[("app.php", code)]),
        Some(PossiblyRed)
    );
}

#[test]
fn a_private_method_has_no_override() {
    let code = "<?php
class Base { public function run() { return $this->step(); } private function step() { return 5; } }
class Child extends Base { private function step() { return time(); } }
";
    assert_eq!(colour_of("Base::run", &[("app.php", code)]), Some(Green));
}

#[test]
fn two_functions_with_one_name_keep_their_own_calls() {
    let first = "<?php\nfunction same() { return time(); }\n";
    let second = "<?php\nfunction same() { return 5; }\n";
    let expected = [("same", Red), ("same", Green)];
    let files = [("a.php", first), ("b.php", second)];
    assert_eq!(
        colours(&files),
        expected.map(|(name, colour)| (name.to_string(), colour))
    );
}

#[test]
fn a_property_hook_is_a_function() {
    let code = "<?php
class Point { public int $x { get => time(); } }
";
    assert_eq!(colour_of("Point::$x::get", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_magic_call_of_a_descendant_does_not_answer_for_an_interface() {
    let code = "<?php
interface Sender { public function send(); }
class Proxy implements Sender {
    public function send() { return 5; }
    public function __call($name, $arguments) { return time(); }
}
function run(Sender $sender) { return $sender->absent(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(NotKnown));
}

#[test]
fn a_documented_method_goes_to_the_magic_call() {
    let code = "<?php
/** @method static int now() */
class Facade { public static function __callStatic($name, $arguments) { return time(); } }
function run() { return Facade::now(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_trait_calls_a_method_of_its_user() {
    let code = "<?php
trait Runs { public function run() { return $this->step(); } }
class User { use Runs; private function step() { return time(); } }
";
    assert_eq!(colour_of("Runs::run", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_parent_call_goes_to_the_parent() {
    let code = "<?php
class Base { public function step() { return 5; } }
class Child extends Base {
    public function step() { return time(); }
    public function run() { return parent::step(); }
}
";
    assert_eq!(colour_of("Child::run", &[("app.php", code)]), Some(Green));
}

#[test]
fn a_new_static_object_can_have_each_descendant() {
    let code = "<?php
class Base { public static function make() { return new static(); } }
class Child extends Base { public function __construct() { time(); } }
";
    assert_eq!(
        colour_of("Base::make", &[("app.php", code)]),
        Some(PossiblyRed)
    );
}

#[test]
fn a_new_static_object_is_a_proof_when_each_constructor_is_red() {
    let code = "<?php
class Base {
    public static function make() { return new static(); }
    public function __construct() { time(); }
}
class Child extends Base { public function __construct() { uniqid(); } }
";
    assert_eq!(colour_of("Base::make", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_function_goes_into_an_anonymous_class() {
    let code = "<?php
function run() {
    return new class(fn() => time()) {
        public function __construct(callable $step) { $step(); }
    };
}
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_static_method_as_a_value_is_exactly_that_method() {
    let code = "<?php
class Base { public static function step() { return 5; } }
class Child extends Base { public static function step() { return time(); } }
function run() { $step = Base::step(...); return $step(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(Green));
}

#[test]
fn a_file_without_a_call_is_not_a_function() {
    let files = [
        ("data.php", "<?php\nreturn [];\n"),
        ("app.php", "<?php\nstrlen('');\n"),
    ];
    assert_eq!(colours(&files), [("app.php".to_string(), Green)]);
}

#[test]
fn an_abstract_magic_call_goes_to_the_descendants() {
    let code = "<?php
abstract class Proxy { abstract public function __call($name, $arguments); }
class Remote extends Proxy { public function __call($name, $arguments) { return 5; } }
class Clock { public function now() { return time(); } }
function run(Clock|Proxy $clock) { return $clock->now(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(PossiblyRed));
}

#[test]
fn an_interface_without_an_implementation_beside_a_red_class_is_not_a_proof() {
    let code = "<?php
interface Remote { public function now(); }
class Clock { public function now() { return time(); } }
function run(Clock|Remote $clock) { return $clock->now(); }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(PossiblyRed));
}

#[test]
fn an_object_of_two_types_has_only_the_methods_of_both() {
    let code = "<?php
interface Keyed {}
interface Items { public function has(); }
class Plain implements Keyed, Items { public function has() { return 5; } }
class Stamped implements Keyed { public function has() { return time(); } }
function run(Keyed $keyed) { return $keyed instanceof Items ? $keyed->has() : 5; }
";
    assert_eq!(colour_of("run", &[("app.php", code)]), Some(Green));
}
