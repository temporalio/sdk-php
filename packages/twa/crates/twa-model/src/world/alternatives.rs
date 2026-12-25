use super::given::Supposition;
use super::{Asked, Breadth, Given};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Constant, Key, Name};
use twa_ir::value::{Links, Source};
use twa_php::declaration::Type;
use twa_php::index::Index;
use twa_php::index::value::Value;

pub struct Facts<'a> {
    pub index: &'a Index,
    pub asked: &'a Asked,
    pub links: &'a Links,
    pub breadth: Breadth,
}

pub(super) struct Alternatives<'a> {
    pub facts: &'a Facts<'a>,
    compared: BTreeMap<Vec<Key>, BTreeSet<Constant>>,
    below: BTreeSet<(Vec<Key>, Option<Key>)>,
    turned: BTreeSet<Vec<Key>>,
}

impl<'a> Alternatives<'a> {
    pub fn new(facts: &'a Facts<'a>, sources: &[Source]) -> Self {
        let mut compared = BTreeMap::<Vec<Key>, BTreeSet<Constant>>::new();
        for (origin, constants) in sources.iter().flat_map(|source| facts.asked.compared.with(source, facts.links)) {
            if !origin.is_below {
                compared.entry(origin.path).or_default().extend(constants);
            }
        }

        let below = sources.iter().flat_map(|source| facts.asked.examined.below(source, facts.links)).collect();
        let turned = sources.iter().flat_map(|source| facts.asked.turned.paths(source, facts.links)).collect();

        Self { facts, compared, below, turned }
    }

    pub fn each(&self, name: &str, hint: Option<&Type>, owner: &str) -> Vec<Given> {
        let own_object = |class: &Name| self.facts.object(class).map(|object| self.objects(class, object));
        let given = |value| match self.supposition(&value) {
            Some(supposition) => Given::supposed(value, owner, supposition),
            None => Given::known(value),
        };
        let mut each: Vec<_> = self.values(name, hint, &[], own_object).into_iter().map(given).collect();
        each.sort_by_key(Given::is_made_up);

        each
    }

    fn supposition(&self, value: &Value) -> Option<Supposition> {
        match value {
            Value::Object { arguments, .. } => {
                arguments.iter().find_map(|(name, value)| self.supposed_at(&[Key::Text(name.as_ref()?.as_bytes().into())], value))
            }
            value => self.supposed_at(&[], value),
        }
    }

    fn supposed_at(&self, path: &[Key], value: &Value) -> Option<Supposition> {
        match value {
            Value::Constant(text @ Constant::Text(_)) if self.is_unnamed(path, text) => Some(Supposition::Text),
            Value::Array(_) if self.turned.contains(path) => Some(Supposition::Count),
            _ => None,
        }
    }

    fn is_unnamed(&self, path: &[Key], own: &Constant) -> bool {
        let is_text = |constant: &&Constant| matches!(constant, Constant::Text(_));
        let mut named = self.compared.get(path).into_iter().flatten().filter(is_text).peekable();

        named.peek().is_some() && !named.any(|constant| constant == own)
    }

    pub fn texts(&self) -> impl Iterator<Item = String> {
        let text = |constant: &Constant| if let Constant::Text(text) = constant { String::from_utf8(text.to_vec()).ok() } else { None };

        self.compared.get(&[][..]).into_iter().flatten().filter_map(text)
    }

    pub fn property(&self, name: &Name, hint: Option<&Type>) -> Vec<Value> {
        let own_object = |class: &Name| self.facts.object(class).map(|object| vec![object]);

        self.values(name, hint, &[Key::Text(name.as_bytes().into())], own_object)
    }

    fn values(&self, name: &str, hint: Option<&Type>, path: &[Key], objects: impl Fn(&Name) -> Option<Vec<Value>>) -> Vec<Value> {
        let Some((hint, is_nullable)) = hint.map(split) else { return vec![] };
        let mut values = match hint {
            Type::Bool => vec![bool(true), bool(false)],
            Type::Int => self.facts.breadth.integers(),
            Type::Array => self.arrays(path),
            Type::Class(class) if self.facts.is_enum(class) => self.facts.cases(class),
            Type::Class(class) => objects(class).unwrap_or_default(),
            _ => self.facts.first(name, Some(hint)).into_iter().collect(),
        };
        let fits = |constant: &&Constant| matches!((hint, constant), (Type::Int, Constant::Int(_)) | (Type::Text, Constant::Text(_)));
        for constant in self.compared.get(path).into_iter().flatten().filter(fits) {
            let value = Value::Constant(constant.clone());
            if !values.contains(&value) {
                values.push(value);
            }
        }
        if matches!(hint, Type::Int | Type::Text) && self.turned.contains(path) {
            values.push(unknown());
        }
        if is_nullable && !values.is_empty() {
            values.insert(0, null());
        }

        values
    }

    fn arrays(&self, path: &[Key]) -> Vec<Value> {
        let below: Vec<_> = self.below.iter().filter(|(before, _)| before == path).map(|(_, key)| key).collect();
        let is_name = |key: &&Key| matches!(key, Key::Text(_));
        let named: Vec<_> = below.iter().copied().flatten().filter(is_name).map(|key| (key.clone(), unknown())).collect();
        let element = if named.len() < below.len() { |_| unknown() } else { int };

        vec![Value::Array([].into()), Value::Array(self.facts.breadth.elements(element).chain(named).collect())]
    }
}

pub(super) fn split(hint: &Type) -> (&Type, bool) {
    match hint {
        Type::Nullable(inner) => (inner, true),
        Type::Union(members) if members.len() == 2 && members.contains(&Type::Null) => {
            let other = members.iter().find(|member| **member != Type::Null);

            (other.unwrap_or(&Type::Null), true)
        }
        hint => (hint, false),
    }
}

pub(super) fn null() -> Value {
    Value::Constant(Constant::Null)
}

pub(super) fn bool(value: bool) -> Value {
    Value::Constant(Constant::Bool(value))
}

pub(super) fn unknown() -> Value {
    Value::Unknown("a value of the input".into())
}

pub(super) fn int(value: i64) -> Value {
    Value::Constant(Constant::Int(value))
}
