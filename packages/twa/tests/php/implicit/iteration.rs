use super::check;
use twa::graph::Colour::{self, Green, PossiblyRed, Red};

fn iterator(name: &str, red: &str) -> String {
    let body = |method: &str| if method == red { "time();" } else { "" };
    format!(
        "class {name} implements Iterator {{
    public function current(): mixed {{ {} return 5; }}
    public function key(): mixed {{ {} return 5; }}
    public function next(): void {{ {} }}
    public function rewind(): void {{ {} }}
    public function valid(): bool {{ {} return false; }}
}}
",
        body("current"),
        body("key"),
        body("next"),
        body("rewind"),
        body("valid"),
    )
}

const USES: &str = "
function each(Items $o) { foreach ($o as $x) {} }
function from(Items $o) { yield from $o; }
function unpacked(Items $o) { return max(5, ...$o); }
function inArray(Items $o) { return [5, ...$o]; }
function toArray(Items $o) { return iterator_to_array($o); }
function size(Items $o) { return iterator_count($o); }
function wrapped(Items $o) { return new LimitIterator($o); }
function inherited(Heir $o) { foreach ($o as $k => $x) {} }
function closure(Items $o) { return (function () use ($o) { foreach ($o as $k => $x) {} })(); }
";

fn colours_of_uses() -> Vec<(&'static str, Colour)> {
    let names = USES.lines().filter_map(|line| {
        let name = line.strip_prefix("function ")?;
        name.split_once('(').map(|(name, _)| name)
    });
    names.map(|name| (name, Red)).collect()
}

#[test]
fn each_walk_calls_the_methods_of_the_iterator() {
    for red in ["rewind", "valid", "current", "key", "next"] {
        let class = iterator("Items", red);
        let code = format!("<?php\n{class}class Heir extends Items {{}}\n{USES}");
        check(&code, &colours_of_uses());
    }
}

#[test]
fn a_walk_calls_the_method_that_gives_the_iterator() {
    let code = "<?php
interface Group extends IteratorAggregate {}
class RedList implements Group { public function getIterator(): Generator { yield time(); } }
class GreenList implements Group { public function getIterator(): Generator { yield 5; } }
function red(RedList $o) { foreach ($o as $x) {} }
function redArray(RedList $o) { return iterator_to_array($o); }
function green(GreenList $o) { foreach ($o as $x) {} }
function both(Group $o) { foreach ($o as $x) {} }
function plain(array $o) { foreach ($o as $x) {} }
";
    let expected = [
        ("red", Red),
        ("redArray", Red),
        ("green", Green),
        ("both", PossiblyRed),
        ("plain", Green),
    ];
    check(code, &expected);
}

#[test]
fn a_walk_of_a_plain_object_calls_no_method_of_an_iterator() {
    let code = "<?php
class Plain { public int $x = 5; public function current() { return time(); } }
function run(Plain $o) { foreach ($o as $x) {} }
";
    check(code, &[("run", Green)]);
}
