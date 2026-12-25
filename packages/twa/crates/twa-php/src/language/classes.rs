use super::libraries;
use std::collections::HashMap;
use std::sync::OnceLock;
use twa_ir::graph::Name;

const TABLE: &str = include_str!(concat!(env!("OUT_DIR"), "/classes.txt"));

struct Class {
    name: &'static str,
    above: Vec<&'static str>,
}

fn classes() -> &'static HashMap<String, Class> {
    static CLASSES: OnceLock<HashMap<String, Class>> = OnceLock::new();

    CLASSES.get_or_init(|| TABLE.lines().chain(libraries::classes()).map(class).collect())
}

fn class(line: &'static str) -> (String, Class) {
    let (name, above) = line.split_once('\t').unwrap_or((line, ""));

    (name.to_ascii_lowercase(), Class { name, above: above.split(',').filter(|class| !class.is_empty()).collect() })
}

pub fn original(name: &str) -> &str {
    classes().get(&name.to_ascii_lowercase()).map_or(name, |class| class.name)
}

pub fn above(name: &str) -> &'static [&'static str] {
    classes().get(&name.to_ascii_lowercase()).map_or(&[], |class| &class.above)
}

pub fn is_known(name: &str) -> bool {
    classes().contains_key(&name.to_ascii_lowercase())
}

pub fn is_a(class: &str, parent: &str) -> bool {
    class.eq_ignore_ascii_case(parent) || above(class).iter().any(|above| above.eq_ignore_ascii_case(parent))
}

pub fn subclasses(parent: &str) -> Vec<Name> {
    let mut below: Vec<Name> = classes().values().filter(|class| is_a(class.name, parent)).map(|class| class.name.into()).collect();
    below.sort();

    below
}
