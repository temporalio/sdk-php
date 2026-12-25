use super::language::Language;
use super::machine::Machine;
use crate::engine::Flow;
use crate::graph::{Constant, Key, Name};
use crate::value::{Atom, Content, Kinds, Shape, Value};
use std::collections::BTreeSet;

#[derive(Clone)]
pub(super) enum Given {
    Value(Value),
    Named(Name, Value),
    Spread(Value),
}

#[derive(Default)]
struct Places<'f> {
    names: Vec<Option<&'f Name>>,
    has_rest: bool,
    count: usize,
    named: BTreeSet<Name>,
    can_fail: bool,
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn check_given(&mut self, flow: &Flow<L::Late>, given: &[Given]) {
        let parameters = &flow.routine.parameters;
        let mut places = Places {
            names: parameters.iter().map(|parameter| (!parameter.is_variadic).then(|| &flow.routine.slots[parameter.slot])).collect(),
            has_rest: parameters.iter().any(|parameter| parameter.is_variadic),
            ..Places::default()
        };
        for given in given {
            match given {
                Given::Value(_) => places.count += 1,
                Given::Named(name, _) => places.name(name),
                Given::Spread(value) => places.spread(&value.content),
            }
        }
        if places.can_fail {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }
    }
}

impl Places<'_> {
    fn name(&mut self, name: &Name) {
        let is_free = match self.names.iter().position(|own| *own == Some(name)) {
            Some(position) => position >= self.count,
            None => self.has_rest,
        };
        self.can_fail |= !self.named.insert(name.clone()) || !is_free;
    }

    fn spread(&mut self, content: &Content) {
        match content.array() {
            Some(shape) if content.atoms().is_empty() && !content.is_open() && shape.rest().is_none() => self.items(shape),
            _ => self.can_fail = true,
        }
    }

    fn items(&mut self, shape: &Shape) {
        let keys = || shape.items().filter(|(_, value)| value.content.single() != Some(&Atom::Constant(Constant::Absent))).map(|(key, _)| key);
        let has_numbers = keys().any(|key| matches!(key, Key::Int(_)));
        let has_a_name_before = !shape.is_in_order() && keys().any(|key| matches!(key, Key::Text(_)));
        self.can_fail |= has_numbers && (!self.named.is_empty() || has_a_name_before);
        for key in keys() {
            match key {
                Key::Text(name) => match std::str::from_utf8(name) {
                    Ok(name) => self.name(&name.into()),
                    Err(_) => self.can_fail |= !self.has_rest,
                },
                Key::Int(_) => self.count += 1,
                Key::Content => self.can_fail = true,
            }
        }
    }
}
