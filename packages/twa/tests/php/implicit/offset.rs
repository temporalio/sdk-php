use super::check;
use twa::graph::Colour::{Green, PossiblyRed, Red};

fn class(name: &str, red: &str) -> String {
    let body = |method: &str| if method == red { "return time();" } else { "" };
    format!(
        "class {name} implements ArrayAccess {{
    public function offsetGet(mixed $k): mixed {{ {} return 5; }}
    public function offsetExists(mixed $k): bool {{ {} return true; }}
    public function offsetSet(mixed $k, mixed $v): void {{ {} }}
    public function offsetUnset(mixed $k): void {{ {} }}
}}
",
        body("offsetGet"),
        body("offsetExists"),
        body("offsetSet"),
        body("offsetUnset"),
    )
}

const USES: &str = "
function read(Map $o) { return $o['a']; }
function deep(Map $o) { $o['a']['b'] = 5; }
function parts(Map $o) { [$a] = $o; return $a; }
function exists(Map $o) { return isset($o['a']); }
function isEmpty(Map $o) { return empty($o['a']); }
function orDefault(Map $o) { return $o['a'] ?? 5; }
function write(Map $o) { $o['a'] = 5; }
function append(Map $o) { $o[] = 5; }
function change(Map $o) { $o['a'] .= 'b'; }
function writeAbsent(Map $o) { $o['a'] ??= 5; }
function item(Map $o) { [$o['a']] = [5]; }
function itemOfWalk(Map $o) { foreach ([5] as $o['a']) {} }
function keyOfWalk(Map $o) { foreach ([5] as $o['a'] => $x) {} }
function remove(Map $o) { unset($o['a']); }
function inherited(Heir $o) { return isset($o['a']) ? $o['a'] : 5; }
function closure(Map $o) { return (fn() => $o['a'])(); }
";

fn colours_of_uses(red: &str) -> Vec<(&'static str, twa::graph::Colour)> {
    let reads = [
        "read",
        "deep",
        "parts",
        "isEmpty",
        "orDefault",
        "change",
        "writeAbsent",
        "inherited",
        "closure",
    ];
    let red: &[&str] = match red {
        "offsetGet" => &reads,
        "offsetExists" => &["exists", "isEmpty", "orDefault", "writeAbsent", "inherited"],
        "offsetSet" => &[
            "write",
            "append",
            "change",
            "writeAbsent",
            "item",
            "itemOfWalk",
            "keyOfWalk",
        ],
        "offsetUnset" => &["remove"],
        _ => &[],
    };
    let names = USES.lines().filter_map(|line| {
        let name = line.strip_prefix("function ")?;
        name.split_once('(').map(|(name, _)| name)
    });
    let colour = |name| if red.contains(&name) { Red } else { Green };
    names.map(|name| (name, colour(name))).collect()
}

#[test]
fn each_use_of_an_offset_calls_its_methods() {
    for red in ["offsetGet", "offsetExists", "offsetSet", "offsetUnset", ""] {
        let class = class("Map", red);
        let code = format!("<?php\n{class}class Heir extends Map {{}}\n{USES}");
        check(&code, &colours_of_uses(red));
    }
}

#[test]
fn an_offset_of_one_of_two_classes_and_of_a_plain_value() {
    let red = class("RedMap", "offsetGet");
    let green = class("GreenMap", "");
    let code = "
function both(RedMap|GreenMap $o) { return $o['a']; }
function plain(array $o) { return $o['a']; }
function letter(string $o) { return $o[0]; }
";
    let expected = [("both", PossiblyRed), ("plain", Green), ("letter", Green)];
    check(&format!("<?php\n{red}{green}{code}"), &expected);
}
