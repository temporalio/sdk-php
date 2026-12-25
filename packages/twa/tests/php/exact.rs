use crate::project::{colour_of, infected, read};
use twa::graph::Colour::{Green, PossiblyRed, Red};
use twa::report::report;

const TEMPLATE: &str = "<?php
abstract class Job {
    public function run() { return $this->step(); }
    public static function start() { return static::label(); }
    public static function make() { return new static(); }
    abstract protected function step();
    abstract protected static function label();
}
class Stamped extends Job {
    public function __construct() { time(); }
    protected function step() { return time(); }
    protected static function label() { return uniqid(); }
}
class Fixed extends Job {
    protected function step() { return 5; }
    protected static function label() { return 'five'; }
}
class Tuned extends Fixed { protected function step() { return time(); } }
final class Last extends Job {
    protected function step() { return time(); }
    protected static function label() { return 'last'; }
}
function anyJob(Job $job) { return $job->run(); }
function redNew() { return (new Stamped())->run(); }
function greenNew() { return (new Fixed())->run(); }
function anyFixed(Fixed $job) { return $job->run(); }
function redFinal(Last $job) { return $job->run(); }
function redWithoutDescendant(Tuned $job) { return $job->run(); }
function redName() { return Stamped::start(); }
function greenName() { return Fixed::start(); }
function redMade() { return Stamped::make(); }
function greenMade() { return Fixed::make(); }
";

fn template(name: &str) -> Option<twa::graph::Colour> {
    colour_of(name, &[("app.php", TEMPLATE)])
}

#[test]
fn a_template_method_through_the_parent_type_is_not_a_proof() {
    assert_eq!(template("anyJob"), Some(PossiblyRed));
}

#[test]
fn a_template_method_of_a_new_object_calls_the_step_of_its_class() {
    assert_eq!(template("redNew"), Some(Red));
    assert_eq!(template("greenNew"), Some(Green));
}

#[test]
fn a_template_method_of_a_class_with_a_descendant_is_not_exact() {
    assert_eq!(template("anyFixed"), Some(PossiblyRed));
}

#[test]
fn a_template_method_of_a_final_class_calls_the_step_of_its_class() {
    assert_eq!(template("redFinal"), Some(Red));
}

#[test]
fn a_template_method_of_a_class_without_a_descendant_calls_the_step_of_its_class() {
    assert_eq!(template("redWithoutDescendant"), Some(Red));
}

#[test]
fn a_static_template_method_calls_the_method_of_the_named_class() {
    assert_eq!(template("redName"), Some(Red));
    assert_eq!(template("greenName"), Some(Green));
}

#[test]
fn a_new_static_object_has_the_constructor_of_the_named_class() {
    assert_eq!(template("redMade"), Some(Red));
    assert_eq!(template("greenMade"), Some(Green));
}

#[test]
fn a_template_method_keeps_its_own_colour() {
    assert_eq!(template("Job::run"), Some(PossiblyRed));
    assert_eq!(template("Job::start"), Some(PossiblyRed));
}

#[test]
fn a_parent_call_comes_back_to_the_class_of_the_object() {
    let code = "<?php
class Base {
    public function run() { return $this->step(); }
    protected function step() { return 5; }
}
class Middle extends Base { public function run() { return parent::run(); } }
class Late extends Middle { protected function step() { return time(); } }
class Early extends Middle { protected function step() { return 5; } }
function red() { return (new Late())->run(); }
function green() { return (new Early())->run(); }
";
    let files = [("app.php", code)];
    assert_eq!(colour_of("red", &files), Some(Red));
    assert_eq!(colour_of("green", &files), Some(Green));
    assert_eq!(colour_of("Middle::run", &files), Some(PossiblyRed));
}

#[test]
fn a_call_of_an_ancestor_by_name_keeps_the_class_of_the_object() {
    let code = "<?php
class Base {
    public function run() { return $this->step(); }
    protected function step() { return 5; }
}
class Middle extends Base {}
class Late extends Middle {
    public function run() { return Base::run(); }
    protected function step() { return time(); }
}
function red() { return (new Late())->run(); }
";
    assert_eq!(colour_of("red", &[("app.php", code)]), Some(Red));
}

#[test]
fn a_method_of_a_trait_runs_for_the_class_that_uses_it() {
    let code = "<?php
trait Runs {
    public function run() { return $this->step(); }
    public static function start() { return self::label(); }
    public function close() { return parent::close(); }
}
class Red { public function close() { return time(); } }
class Green { public function close() { return 5; } }
class Stamped extends Red {
    use Runs;
    private function step() { return time(); }
    private static function label() { return uniqid(); }
}
class Fixed extends Green {
    use Runs;
    private function step() { return 5; }
    private static function label() { return 'five'; }
}
function redStep() { return (new Stamped())->run(); }
function greenStep() { return (new Fixed())->run(); }
function redSelf() { return Stamped::start(); }
function greenSelf() { return Fixed::start(); }
function redParent() { return (new Stamped())->close(); }
function greenParent() { return (new Fixed())->close(); }
";
    let files = [("app.php", code)];
    assert_eq!(colour_of("redStep", &files), Some(Red));
    assert_eq!(colour_of("greenStep", &files), Some(Green));
    assert_eq!(colour_of("redSelf", &files), Some(Red));
    assert_eq!(colour_of("greenSelf", &files), Some(Green));
    assert_eq!(colour_of("redParent", &files), Some(Red));
    assert_eq!(colour_of("greenParent", &files), Some(Green));
}

#[test]
fn a_private_method_is_the_method_of_the_class_that_calls_it() {
    let code = "<?php
class Base {
    public function run() { return $this->step(); }
    private function step() { return 5; }
}
class Child extends Base { public function step() { return time(); } }
function green() { return (new Child())->run(); }
";
    assert_eq!(colour_of("green", &[("app.php", code)]), Some(Green));
}

#[test]
fn a_closure_in_an_inherited_method_belongs_to_the_class_of_the_object() {
    let code = "<?php
abstract class Job {
    public function each(array $x) { return array_map(fn($v) => $this->step(), $x); }
    public function wrap(callable $f, array $x) { $this->step(); return array_map(fn($v) => $f(), $x); }
    abstract protected function step();
}
class Stamped extends Job { protected function step() { return time(); } }
class Fixed extends Job { protected function step() { return 5; } }
function redEach() { return (new Stamped())->each([]); }
function greenEach() { return (new Fixed())->each([]); }
function redGiven() { return (new Fixed())->wrap('time', []); }
function greenGiven() { return (new Fixed())->wrap(fn() => 5, []); }
";
    let files = [("app.php", code)];
    assert_eq!(colour_of("redEach", &files), Some(Red));
    assert_eq!(colour_of("greenEach", &files), Some(Green));
    assert_eq!(colour_of("redGiven", &files), Some(Red));
    assert_eq!(colour_of("greenGiven", &files), Some(Green));
    assert_eq!(colour_of("Job::each", &files), Some(PossiblyRed));
}

#[test]
fn a_closure_with_a_different_object_calls_the_methods_of_that_object() {
    let code = "<?php
class Clock { private function now() { return time(); } }
class Reader {
    public function read() {
        return \\Closure::bind(fn() => $this->now(), new Clock(), Clock::class);
    }
}
";
    assert_eq!(
        colour_of("{closure:Reader::read:5}", &[("app.php", code)]),
        Some(Red)
    );
}

#[test]
fn a_recursion_between_two_methods_of_one_class_has_an_end() {
    let code = "<?php
abstract class Walk {
    public function down(int $n) { return $n ? $this->up($n - 1) : $this->step(); }
    public function up(int $n) { return $n ? $this->down($n - 1) : 5; }
    abstract protected function step();
}
class Stamped extends Walk { protected function step() { return time(); } }
class Fixed extends Walk { protected function step() { return 5; } }
function red() { return (new Stamped())->up(5); }
function green() { return (new Fixed())->up(5); }
";
    let files = [("app.php", code)];
    assert_eq!(colour_of("red", &files), Some(Red));
    assert_eq!(colour_of("green", &files), Some(Green));
}

#[test]
fn the_report_has_each_function_one_time() {
    let code = "<?php
abstract class Job {
    public function run() { return $this->step(); }
    abstract protected function step();
}
class Stamped extends Job { protected function step() { return time(); } }
class Fixed extends Job { protected function step() { return 5; } }
function red() {
    return (new Stamped())->run();
}
function green() { return (new Fixed())->run(); }
";
    let project = read(&[("app.php", code)]);
    let expected = "Stamped::step
    app.php:6 calls time

red
    app.php:9 calls Job::run
    app.php:3 calls Stamped::step
    app.php:6 calls time

2 red, 1 grey (1 possible red target, 0 target not known), 2 green
";
    assert_eq!(report(&project, &infected(&project)), expected);
}
