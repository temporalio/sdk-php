use super::link::{Link, Links, Variable};
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

#[derive(Default)]
pub struct Memory {
    links: BTreeMap<Variable, Links>,
    pub has_changed: bool,
}

impl Memory {
    pub fn put(&mut self, variable: Variable, links: &Links) {
        let known = self.links.entry(variable).or_default();
        let before = known.len();
        known.extend(links);
        self.has_changed |= known.len() != before;
    }

    pub fn get(&self, variable: &Variable) -> Links {
        self.links.get(variable).cloned().unwrap_or_default()
    }

    pub fn fields_of(&self, object: usize) -> Links {
        let variables = self.links.iter();
        let fields = variables.filter(
            |(variable, _)| matches!(variable, Variable::Field(owner, _) if *owner == object),
        );
        let links = fields.flat_map(|(_, links)| links).copied();
        links.filter(|link| *link != Link::Object(object)).collect()
    }
}

pub struct Records<K, V> {
    numbers: HashMap<K, usize>,
    pub rows: Vec<V>,
}

impl<K, V> Default for Records<K, V> {
    fn default() -> Self {
        Self {
            numbers: HashMap::new(),
            rows: vec![],
        }
    }
}

impl<K: Eq + Hash, V> Records<K, V> {
    pub fn number(&mut self, key: K, row: impl FnOnce() -> V) -> usize {
        let next = self.rows.len();
        let number = *self.numbers.entry(key).or_insert(next);
        if number == next {
            self.rows.push(row());
        }
        number
    }
}
