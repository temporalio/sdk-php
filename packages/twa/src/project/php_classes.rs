use super::BUILT_IN;
use std::collections::HashMap;
use std::sync::OnceLock;

pub fn is_built_in(name: &str) -> bool {
    matches!(name, "Stringable" | "Countable" | "Traversable" | "ArrayAccess" | "JsonSerializable" | "UnitEnum" | "DateTimeInterface")
        || BUILT_IN.iter().any(|(class, _)| *class == name)
}

fn php_class(name: &str) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| include_str!("../classes.txt").lines().map(|line| line.split_once(' ').unwrap_or((line, ""))).collect());

    names.get(name.to_ascii_lowercase().as_str()).copied()
}

pub fn is_php_class(name: &str) -> bool {
    php_class(name).is_some()
}

pub fn is_php_data(name: &str) -> bool {
    php_class(name) == Some("")
}
