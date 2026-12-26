use crate::colour::{all_are, colours};
use crate::folder::{Folder, failure, success};
use twa::graph::Colour::{self, Green, Red};

const READ: &str = "return self::$items;";
const WRITE: &str = "self::$items = $x;";

fn registry(write: &str, read: &str) -> Vec<Option<Colour>> {
    let code = format!(
        "<?php
class Registry {{
    private static $items = [];
    private static $other = [];
    public static function write($x) {{ {write} }}
    public static function read($x) {{ {read} }}
}}
"
    );
    colours(
        &[("app.php", &code)],
        &["Registry::write", "Registry::read"],
    )
}

fn each_write_is(colour: Colour, writes: &[&str]) {
    for write in writes {
        let found = registry(write, READ);
        assert_eq!(found, vec![Some(colour), Some(Red)], "{write}");
    }
}

fn each_read_is(colour: Colour, reads: &[&str]) {
    for read in reads {
        let found = registry(WRITE, read);
        assert_eq!(found, vec![Some(Green), Some(colour)], "{read}");
    }
}

#[test]
fn a_property_that_the_project_writes_is_changeable() {
    each_write_is(
        Green,
        &[
            WRITE,
            "self::$items[] = $x;",
            "self::$items[$x] = 1;",
            "self::$items['a']['b'] = 1;",
            "self::$items['a'][] = 1;",
            "unset(self::$items[$x]);",
            "unset($x[0], self::$items['a']['b']);",
        ],
    );
}

#[test]
fn a_destructuring_and_a_foreach_write_a_property() {
    each_write_is(
        Green,
        &[
            "[self::$items] = $x;",
            "['a' => self::$items] = $x;",
            "[[self::$items['a']]] = $x;",
            "list(, self::$items) = $x;",
            "foreach ($x as self::$items) {}",
            "foreach ($x as self::$items => $item) {}",
            "foreach ($x as [self::$items]) {}",
        ],
    );
}

#[test]
fn a_change_of_the_old_value_reads_and_writes_a_property() {
    each_write_is(
        Red,
        &[
            "self::$items ??= $x;",
            "self::$items += $x;",
            "self::$items .= $x;",
            "self::$items['a'] ??= $x;",
            "self::$items++;",
            "self::$items--;",
            "++self::$items;",
            "--self::$items['a'];",
        ],
    );
}

#[test]
fn a_reference_reads_and_writes_a_property() {
    each_write_is(
        Red,
        &[
            "$items = &self::$items;",
            "$items = &self::$items['a'];",
            "$x = [&self::$items];",
            "foreach (self::$items as &$item) {}",
            "foreach (self::$items['a'] as $key => &$item) {}",
        ],
    );
}

#[test]
fn a_function_that_reads_a_changeable_property_is_red() {
    each_read_is(
        Red,
        &[
            READ,
            "return self::$items[$x];",
            "return isset(self::$items[$x]);",
            "if (self::$items === []) { return 1; }",
            "foreach (self::$items as $item) {}",
            "$x[self::$items] = 1;",
            "self::$other[self::$items] = 1;",
            "self::$other = self::$items;",
            "[self::$items => self::$other] = $x;",
            "self::$items->name = 1;",
            "return self::$items->name();",
            "return array_map(fn () => self::$items, $x);",
            "return array_map(function () { return self::$items; }, $x);",
        ],
    );
}

#[test]
fn a_function_without_a_read_is_green() {
    each_read_is(
        Green,
        &[
            WRITE,
            "return self::$other;",
            "return self::$absent;",
            "$items = 1; return $items;",
            "return self::class;",
        ],
    );
}

#[test]
fn a_property_that_nobody_writes_is_a_constant() {
    let nothing = vec![Some(Green), Some(Green)];
    assert_eq!(registry("return self::$items;", READ), nothing);
    assert_eq!(registry("self::$other = self::$items;", READ), nothing);
    assert_eq!(registry("$items = 1;", READ), nothing);
}

#[test]
fn a_name_that_the_code_does_not_give_is_no_property() {
    let nothing = vec![Some(Green), Some(Green)];
    assert_eq!(registry("$x::$items = 1;", READ), nothing);
    assert_eq!(registry("self::$$x = 1;", READ), nothing);
    each_read_is(
        Green,
        &[
            "return $x::$items;",
            "$class = self::class; return $class::$items;",
            "$object = new self(); return $object::$items;",
            "return self::$$x;",
        ],
    );
}

const FAMILY: &str = "<?php
class Base {
    protected static $items = [];
    public static function read() { return self::$items; }
    public static function readLate() { return static::$items; }
}
class Child extends Base {
    public static function readParent() { return parent::$items; }
    public static function readChild() { return self::$items; }
}
class Redeclared extends Base {
    protected static $items = [];
    public static function readRedeclared() { return self::$items; }
}
class Same {
    public static $items = [];
    public static function readSame() { return self::$items; }
}
function readBase() { return Base::$items; }
function readOfChild() { return \\Child::$items; }
";

#[test]
fn each_name_of_a_class_finds_the_declaration() {
    for write in [
        "class Writer extends Base { static function write($x) { self::$items = $x; } }",
        "class Writer extends Base { static function write($x) { static::$items = $x; } }",
        "class Writer extends Child { static function write($x) { parent::$items = $x; } }",
        "class Writer extends Base { static function write($x) { Child::$items = $x; } }",
        "class Writer extends Base { static function write($x) { base::$items = $x; } }",
    ] {
        let writer = format!("<?php {write}");
        let found = colours(
            &[("family.php", FAMILY), ("writer.php", &writer)],
            &[
                "Base::read",
                "Base::readLate",
                "Child::readParent",
                "Child::readChild",
                "readBase",
                "readOfChild",
                "Writer::write",
                "Redeclared::readRedeclared",
                "Same::readSame",
            ],
        );
        let red = [Some(Red); 6];
        let green = [Some(Green); 3];
        assert_eq!(found, [red.as_slice(), &green].concat(), "{write}");
    }
}

#[test]
fn a_property_of_a_trait_is_one_declaration() {
    let code = "<?php
trait Keeps {
    private static $items = [];
    public static function keep($x) { self::$items = $x; }
    public static function kept() { return static::$items; }
}
class First {
    use Keeps;
    public static function read() { return self::$items; }
}
class Second extends First {
    public static function readOfParent() { return First::$items; }
}
";
    let names = [
        "Keeps::keep",
        "Keeps::kept",
        "First::read",
        "Second::readOfParent",
    ];
    let expected = [Some(Green), Some(Red), Some(Red), Some(Red)];
    assert_eq!(colours(&[("app.php", code)], &names), expected);
}

#[test]
fn a_property_of_an_anonymous_class_is_changeable() {
    let code = "<?php
function run($x) {
    return new class($x) {
        private static $items = [];
        public function __construct($x) { $x[] = self::$items; self::$items = $x; }
    };
}
";
    assert_eq!(colours(&[("app.php", code)], &["run"]), [Some(Red)]);
}

const PACKAGE: &str = "<?php
class Flags {
    public static $isOn = false;
    public static function turn() { self::$isOn = !self::$isOn; }
}
";

#[test]
fn a_package_has_no_static_state() {
    let code = "<?php
function turn() { Flags::$isOn = true; }
function read() { return Flags::$isOn; }
class Mine extends Flags {
    public static function readMine() { return self::$isOn; }
}
";
    let files = [("vendor/a/b/Flags.php", PACKAGE), ("app.php", code)];
    let names = ["Flags::turn", "turn", "read", "Mine::readMine"];
    assert_eq!(colours(&files, &names), [Some(Green); 4]);
}

#[test]
fn a_package_does_not_write_or_read_a_property_of_the_project() {
    let code = "<?php
class Mine {
    public static $written = 1;
    public static $read = 1;
    public static function read() { return self::$written; }
    public static function write($x) { self::$read = $x; }
}
";
    let package = "<?php
class Package {
    public static function write($x) { Mine::$written = $x; }
    public static function read() { return Mine::$read; }
}
";
    let files = [("app.php", code), ("vendor/a/b/Package.php", package)];
    assert_eq!(
        colours(&files, &["Mine::read", "Package::read"]),
        [Some(Green); 2]
    );
}

#[test]
fn a_static_variable_that_its_function_writes_is_changeable() {
    all_are(
        Red,
        &[
            "static $n = 0; return ++$n;",
            "static $n = 0; $n++; return $n;",
            "static $n; $n ??= $x; return $n;",
            "static $a, $n = []; $n[$x] = 1; return $n[$x];",
            "static $n = []; if (!isset($n[$x])) { $n[$x] = 1; }",
            "static $n = []; [$n] = $x; return \"a $n\";",
            "static $n = []; $n = $x; return array_map(fn () => $n, $x);",
            "static $n = 0; $n = $x; return array_map(function () use ($n) { return $n; }, $x);",
            "static $n = 0; return array_map(function () use (&$n) { $n = 1; }, $x);",
        ],
    );
}

#[test]
fn a_static_variable_without_a_write_or_a_read_is_green() {
    all_are(
        Green,
        &[
            "static $n = 5; return $n;",
            "static $n = 5; $n = $x;",
            "static $n = 5; $x[$n] = 1; return $n;",
            "static $n = 5; $$x = 1; return $n;",
            "static $n = 5; $other = $n; $other++; return $other;",
            "$n = 5; $n++; return $n;",
            "static $n = 5; return array_map(fn ($n) => $n++, $x);",
            "static $n = 5; return array_map(fn () => $n++, $x);",
            "static $n = 5; return array_map(function ($n) { return $n++; }, $x);",
            "static $n = 5; return array_map(function () use ($n) { return $n++; }, $x);",
            "static $n = 5; $n = $x; return array_map(fn ($n) => $n, $x);",
        ],
    );
}

#[test]
fn a_static_variable_belongs_to_its_function() {
    let code = "<?php
function first($x) { static $n = 0; $n = $x; }
function second($x) { static $n = 0; return $n; }
class Counter {
    private static $n = 0;
    public static function read() { static $n = 0; $n = 1; return self::$n; }
}
";
    let names = ["first", "second", "Counter::read"];
    assert_eq!(colours(&[("app.php", code)], &names), [Some(Green); 3]);
}

#[test]
fn a_static_variable_of_a_closure_belongs_to_one_object() {
    all_are(
        Green,
        &["return array_map(function () { static $n = 0; return ++$n; }, $x);"],
    );
}

const WORKFLOW: &str = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(string $id) {
        return App\\Registry::get($id);
    }
}
";

fn registry_with(line: &str) -> String {
    format!(
        "<?php
namespace App;
final class Registry {{
    private static array $items = [];
    public static function add(string $id): void {{
        self::$items[$id] = true;
    }}
    public static function get(string $id) {{
        {line}
    }}
}}
"
    )
}

fn folder(line: &str) -> Folder {
    Folder::with(&[
        ("src/Order.php", WORKFLOW),
        ("src/Registry.php", &registry_with(line)),
    ])
}

const LINE: &str = "return self::$items[$id];";

const ENTRY: &str = "[[trusted]]
file = \"src/Registry.php\"
function = \"App\\\\Registry::get\"
line = \"return self::$items[$id];\"
calls = \"App\\\\Registry::$items\"
red = [\"App\\\\Registry::$items\"]
count = 1
";

#[test]
fn a_red_path_names_the_property() {
    let expected = "Order::run is red
    src/Registry.php:9 return self::$items[$id];
        in function App\\Registry::get
        calls App\\Registry::$items
            App\\Registry::$items (static state)
        src/Order.php:6 calls App\\Registry::get
        src/Registry.php:9 reads App\\Registry::$items (static state)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder(LINE).check(), failure(expected));
}

#[test]
fn a_red_path_names_the_static_variable() {
    let folder = folder("static $calls = 0; return ++$calls;");
    let expected = "Order::run is red
    src/Registry.php:9 static $calls = 0; return ++$calls;
        in function App\\Registry::get
        calls $calls
            $calls (static state)
        src/Order.php:6 calls App\\Registry::get
        src/Registry.php:9 reads $calls (static state)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn a_read_that_the_user_trusts_is_silent() {
    let folder = folder(LINE);
    folder.trust(ENTRY);
    let expected = "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 1 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), success(expected));
}

#[test]
fn a_changed_read_is_an_error_again() {
    let folder = folder("return self::$items[$id] ?? null;");
    folder.trust(ENTRY);
    let expected = "Order::run is red
    src/Registry.php:9 return self::$items[$id] ?? null;
        in function App\\Registry::get
        calls App\\Registry::$items
            App\\Registry::$items (static state)
        src/Order.php:6 calls App\\Registry::get
        src/Registry.php:9 reads App\\Registry::$items (static state)

twa-baseline.toml has an outdated entry: src/Registry.php App\\Registry::get
    return self::$items[$id];
        calls App\\Registry::$items
        count 1, now 0

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 1.
";
    assert_eq!(folder.check(), failure(expected));
}
