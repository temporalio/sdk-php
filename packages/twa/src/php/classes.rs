use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!(concat!(env!("OUT_DIR"), "/php_classes.txt"));

fn php_class(name: &str) -> Option<&'static str> {
    static CLASSES: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let classes = CLASSES.get_or_init(|| TABLE.lines().map(|line| line.split_once(' ').unwrap_or((line, ""))).collect());

    classes.get(name.to_ascii_lowercase().as_str()).copied()
}

pub fn is_php_class(name: &str) -> bool {
    php_class(name).is_some()
}

pub fn is_php_data(name: &str) -> bool {
    php_class(name) == Some("")
}
