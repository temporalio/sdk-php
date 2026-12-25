use super::class::Class;
use super::group::{FAMILY, Group, Rows};
use super::groups::GROUPS;
use super::names;
use std::collections::HashMap;
use std::sync::OnceLock;
use twa_ir::effect::Read;

type Classes = HashMap<&'static str, Class>;

struct Rules {
    names: Classes,
    families: Vec<(&'static Group, &'static str, Class)>,
    others: Classes,
}

pub fn function_class(name: &str) -> Option<Class> {
    static CLASSES: OnceLock<Classes> = OnceLock::new();

    CLASSES.get_or_init(|| classes(|group| &group.functions, names::functions())).get(name).copied()
}

pub fn constant_class(name: &str) -> Option<Class> {
    static CLASSES: OnceLock<Classes> = OnceLock::new();
    let names = || names::constants().iter().map(|(name, constant)| (*name, constant.extension));

    CLASSES.get_or_init(|| classes(|group| &group.constants, names())).get(name).copied()
}

pub fn constant_read(name: &str) -> Option<Read> {
    match constant_class(name)? {
        Class::Reads(reads) => reads.first().copied(),
        Class::NotKnown(_) => None,
    }
}

fn classes(rows: fn(&'static Group) -> &'static Rows, names: impl Iterator<Item = (&'static str, &'static str)>) -> Classes {
    let rules = Rules::of(rows);

    names.filter_map(|(name, extension)| Some((name, rules.class(name, extension)?))).collect()
}

impl Rules {
    fn of(rows: fn(&'static Group) -> &'static Rows) -> Self {
        let mut rules = Self { names: HashMap::new(), families: vec![], others: HashMap::new() };
        for group in GROUPS {
            for (name, class) in rows(group).all() {
                match name.strip_suffix(FAMILY) {
                    Some(start) => rules.families.push((group, start, class)),
                    None => {
                        rules.names.insert(name, class);
                    }
                }
            }
            if let Some(other) = rows(group).other {
                rules.others.extend(group.extensions.iter().map(|extension| (*extension, other)));
            }
        }

        rules
    }

    fn class(&self, name: &str, extension: &str) -> Option<Class> {
        let is_member = |(group, start, _): &&(&Group, &str, Class)| name.starts_with(start) && group.extensions.contains(&extension);
        let family = || self.families.iter().filter(is_member).max_by_key(|(_, start, _)| start.len()).map(|(.., class)| *class);

        self.names.get(name).copied().or_else(family).or_else(|| self.others.get(extension).copied())
    }
}
