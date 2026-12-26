use super::check;
use twa::graph::Colour::{self, Green, PossiblyRed, Red};

fn class(name: &str, red: &str) -> String {
    let body = |method: &str| if method == red { "time();" } else { "" };
    format!(
        "class {name} {{
    public int $seen = 5;
    protected int $guarded = 5;
    private array $kept = [];
    public function __get(string $name): mixed {{ {} return $this->kept[$name]; }}
    public function __set(string $name, mixed $value): void {{ {} $this->kept[$name] = $value; }}
    public function __isset(string $name): bool {{ {} return isset($this->kept[$name]); }}
    public function __unset(string $name): void {{ {} unset($this->kept[$name]); }}
    public function own() {{ return $this->kept; }}
}}
",
        body("__get"),
        body("__set"),
        body("__isset"),
        body("__unset"),
    )
}

const USES: &str = "
function read(Row $o) { return $o->absent; }
function hidden(Row $o) { return $o->kept; }
function guarded(Row $o) { return $o->guarded; }
function safe(?Row $o) { return $o?->absent; }
function deep(Row $o) { $o->absent['a'] = 5; }
function exists(Row $o) { return isset($o->absent); }
function isEmpty(Row $o) { return empty($o->absent); }
function orDefault(Row $o) { return $o->absent ?? 5; }
function write(Row $o) { $o->absent = 5; }
function change(Row $o) { $o->absent .= 'a'; }
function increase(Row $o) { $o->absent++; }
function decrease(Row $o) { --$o->absent; }
function remove(Row $o) { unset($o->absent); }
function inherited(Heir $o) { return $o->absent; }
function closure(Row $o) { return (fn() => $o->absent)(); }
function declared(Row $o) { $o->seen = 6; return isset($o->seen) ? $o->seen : $o->own(); }
";

fn colours_with(red: &[&str]) -> Vec<(&'static str, Colour)> {
    let names = USES.lines().filter_map(|line| {
        let name = line.strip_prefix("function ")?;
        name.split_once('(').map(|(name, _)| name)
    });
    let colour = |name| if red.contains(&name) { Red } else { Green };
    names.map(|name| (name, colour(name))).collect()
}

#[test]
fn each_use_of_an_absent_property_calls_its_methods() {
    let reads = [
        "read",
        "hidden",
        "guarded",
        "safe",
        "deep",
        "isEmpty",
        "orDefault",
        "change",
        "increase",
        "decrease",
        "inherited",
        "closure",
    ];
    let uses: [(&str, &[&str]); 5] = [
        ("__get", &reads),
        ("__set", &["write", "change", "increase", "decrease"]),
        ("__isset", &["exists", "isEmpty", "orDefault"]),
        ("__unset", &["remove"]),
        ("", &[]),
    ];
    for (method, red) in uses {
        let class = class("Row", method);
        let code = format!("<?php\n{class}class Heir extends Row {{}}\n{USES}");
        check(&code, &colours_with(red));
    }
}

#[test]
fn a_property_of_one_of_two_classes() {
    let red = class("RedRow", "__get");
    let green = class("GreenRow", "");
    let code = "
class Plain extends Base { public int $absent = 5; }
class Magic extends Base { public function __get(string $name): mixed { return time(); } }
abstract class Base {}
function either(RedRow|GreenRow $o) { return $o->absent; }
function descendant(Base $o) { return $o->absent; }
function unknownName(RedRow $o, string $name) { return $o->$name; }
function knownName(RedRow $o) { $name = 'seen'; return $o->$name; }
";
    let expected = [
        ("either", PossiblyRed),
        ("descendant", PossiblyRed),
        ("unknownName", PossiblyRed),
        ("knownName", Green),
    ];
    check(&format!("<?php\n{red}{green}{code}"), &expected);
}

#[test]
fn a_trait_sees_the_properties_of_its_user() {
    let code = "<?php
trait Reads { public function read() { return $this->kept; } }
class Row {
    use Reads;
    private int $kept = 5;
    public function __get(string $name): mixed { return time(); }
}
class Bare { use Reads; public function __get(string $name): mixed { return time(); } }
function green(Row $o) { return $o->kept(); }
";
    check(code, &[("Reads::read", PossiblyRed)]);
}

#[test]
fn a_method_of_a_parent_sees_its_private_property() {
    let code = "<?php
class Base { private int $kept = 5; public function read() { return $this->kept; } }
class Child extends Base { public function __get(string $name): mixed { return time(); } }
function run(Child $o) { return $o->read(); }
";
    check(code, &[("Base::read", Green), ("run", Green)]);
}

#[test]
fn a_property_is_read_after_a_write() {
    let code = "<?php
class RedReads {
    public function __get(string $name): mixed { return time(); }
    public function __set(string $name, mixed $value): void {}
    public function own() { $this->a = 1; return $this->a; }
}
final class FinalReads extends RedReads {}
function run(FinalReads $o) { $o->a = 1; return $o->a; }
function write(FinalReads $o) { $o->a = 1; }
";
    let expected = [("RedReads::own", Red), ("run", Red), ("write", Green)];
    check(code, &expected);
}
