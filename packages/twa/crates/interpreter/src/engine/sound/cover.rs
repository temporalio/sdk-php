use super::facts::Seen;
use super::print::field;
use super::real::{DEPTH, Real, text};
use super::watch::Births;
use crate::engine::bound::graph::Graph;
use crate::engine::frame::Frame;
use crate::engine::object::{Object, Target};
use crate::value::{self, Array, Slot, Value as RealValue};
use std::collections::HashMap;
use twa_ir::graph::{Constant, Float, FunctionId, Key, Site};
use twa_ir::value::{Atom, Content, Kinds, NameId, Shape, Value};

const HIDDEN: char = '#';
const TURNS: usize = 3;

pub struct Cover<'a> {
    pub graph: &'a Graph,
    pub births: &'a Births,
    pub first: usize,
    pub names: HashMap<NameId, Real>,
}

pub type Verdict = Result<(), (&'static str, String)>;

impl Cover<'_> {
    pub fn state(&mut self, seen: &Seen, frame: &Frame, is_entry: bool) -> Verdict {
        for (register, value) in seen.state.registers() {
            if let Some(real) = frame.registers.get(register).and_then(Real::of_register) {
                self.value("a register", &format!("%{register}"), value, &real)?;
            }
        }
        for (slot, (raw, looked)) in seen.state.slots().iter().zip(&seen.looked).enumerate() {
            if !is_entry && raw.name.is_none() && raw.content.has(&Constant::Absent) {
                continue;
            }
            let name = &frame.routine.slots[slot];
            let real = Real::of_slot(frame, slot);
            if name.starts_with(HIDDEN) && matches!(real, Real::Absent) {
                continue;
            }
            if is_cell(&raw.content) {
                self.bind(raw, &real, name)?;
            } else {
                self.bind(raw, &real.clone().plain(), name)?;
            }
            self.inside("a slot", &format!("${name}"), &looked.content, &real.plain())?;
        }
        for _ in 0..TURNS {
            for (pointer, key, value) in seen.state.known() {
                self.known(pointer, key, value)?;
            }
        }
        for (name, content) in seen.state.facts() {
            if let Some(real) = self.names.get(&name).cloned()
                && !(is_cell(content) && matches!(real, Real::Absent))
            {
                self.inside("a fact", &format!("{name:?}"), content, &real)?;
            }
        }

        Ok(())
    }

    fn known(&mut self, pointer: NameId, key: &Key, value: &Value) -> Verdict {
        let real = match (self.names.get(&pointer), key) {
            (Some(Real::Cell(cell)), Key::Content) => Real::Value(cell.borrow().clone()),
            (Some(Real::Value(RealValue::Object(object))), Key::Text(name)) => match field(object, name) {
                Some(real) => real,
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        let real = match real {
            Real::Absent if matches!(key, Key::Text(_)) && value.content.has(&Constant::Null) => Real::Value(RealValue::Null),
            real if is_cell(&value.content) => real,
            real => real.plain(),
        };

        self.value("a known field", &format!("{pointer:?}.{key:?}"), value, &real)
    }

    fn value(&mut self, claim: &'static str, place: &str, value: &Value, real: &Real) -> Verdict {
        self.bind(value, real, place)?;

        self.inside(claim, place, &value.content, real)
    }

    fn bind(&mut self, value: &Value, real: &Real, place: &str) -> Verdict {
        let Some(name) = value.name else { return Ok(()) };
        let known = self.names.entry(name).or_insert_with(|| real.clone());
        if known.is_same(real) {
            return Ok(());
        }
        Err(("a name", format!("{place} is {}, and a different place with the same name is {}", real.text(), known.text())))
    }

    pub fn inside(&self, claim: &'static str, place: &str, content: &Content, real: &Real) -> Verdict {
        let is_inside = match real {
            Real::Absent => content.has(&Constant::Absent),
            Real::Cell(cell) => self.has_cell(content, &cell.borrow(), DEPTH),
            Real::Value(value) => self.has_cell(content, value, DEPTH),
        };

        if is_inside { Ok(()) } else { Err((claim, format!("{place} is {}, and the engine says {}", real.text(), print(content)))) }
    }

    fn has_cell(&self, content: &Content, value: &RealValue, depth: usize) -> bool {
        is_cell(content) || self.has(content, value, depth)
    }

    fn has(&self, content: &Content, value: &RealValue, depth: usize) -> bool {
        match value {
            RealValue::Null => content.has(&Constant::Null),
            RealValue::Bool(value) => content.has(&Constant::Bool(*value)),
            RealValue::Int(value) => content.has(&Constant::Int(*value)),
            RealValue::Float(value) if value.is_nan() => {
                content.kinds().has(Kinds::FLOAT) || content.constants().any(|constant| matches!(constant, Constant::Float(own) if own.0.is_nan()))
            }
            RealValue::Float(value) => content.has(&Constant::Float(Float(*value))),
            RealValue::Text(text) => content.has(&Constant::Text(text.clone())),
            RealValue::Array(array) => {
                depth == 0 || content.kinds().has(Kinds::ARRAY) || content.array().is_some_and(|shape| self.has_items(shape, array, depth - 1))
            }
            RealValue::Object(object) => self.has_object(content, object),
            RealValue::Unknown(_) => true,
        }
    }

    fn has_items(&self, shape: &Shape, array: &Array, depth: usize) -> bool {
        let is_item = |(key, slot): (&value::Key, &Slot)| {
            let item = shape.get(Some(&key_of(key)), &mut vec![]);
            match slot {
                Slot::Reference(cell) => self.has_cell(&item.content, &cell.borrow(), depth),
                Slot::Value(value) => self.has_cell(&item.content, value, depth),
            }
        };
        let is_present = |key: &Key| array.items.keys().any(|own| key_of(own) == *key);

        array.items.iter().all(is_item) && shape.items().all(|(key, item)| is_present(key) || item.content.has(&Constant::Absent))
    }

    fn has_object(&self, content: &Content, object: &Object) -> bool {
        let is_closure = object.closure().is_some();
        let kind = if is_closure { Kinds::FUNCTION } else { Kinds::OBJECT };
        let is_atom = |atom: &Atom| match atom {
            Atom::Function(function) | Atom::Method(_, function) => self.is_target(object, *function),
            Atom::Closure(site, function) => self.is_target(object, *function) && self.births.site(object).is_none_or(|own| own == *site),
            Atom::Object(site, class) => object.class.name.eq_ignore_ascii_case(class) && self.births.site(object).is_none_or(|own| own == *site),
            Atom::Coroutine(_) => object.generator().is_some(),
            Atom::Constant(_) | Atom::Cell(_) => false,
        };

        content.kinds().has(kind) || content.classes().iter().any(|class| object.class.is_named(class)) || content.atoms().iter().any(is_atom)
    }

    fn is_target(&self, object: &Object, function: FunctionId) -> bool {
        let Some(closure) = object.closure() else { return false };
        match (&closure.target, self.graph.source(function)) {
            (Target::User(own), Some(position)) => own.id.0 as usize == position + self.first,
            (Target::User(_), None) => false,
            (_, position) => position.is_none(),
        }
    }
}

pub fn cells(content: &Content) -> impl Iterator<Item = Site> {
    content.atoms().iter().filter_map(|atom| if let Atom::Cell(site) = atom { Some(*site) } else { None })
}

pub fn is_cell(content: &Content) -> bool {
    cells(content).next().is_some()
}

fn key_of(key: &value::Key) -> Key {
    match key {
        value::Key::Int(number) => Key::Int(*number),
        value::Key::Text(text) => Key::Text(text.clone()),
    }
}

pub fn print(content: &Content) -> String {
    let atoms = content.atoms().iter().map(|atom| match atom {
        Atom::Constant(Constant::Text(text)) => format!("{:?}", String::from_utf8_lossy(text)),
        Atom::Constant(constant) => format!("{constant:?}"),
        other => format!("{other:?}"),
    });
    let shape = content.array().map(|shape| {
        let items: Vec<_> = shape.items().map(|(key, item)| format!("{}: {}", key_text(key), print(&item.content))).collect();
        let rest = shape.rest().map(|rest| format!(" ..{}", print(&rest.content))).unwrap_or_default();

        format!("[{}{rest}]", items.join(", "))
    });
    let kinds = [
        (Kinds::INT, "int"),
        (Kinds::FLOAT, "float"),
        (Kinds::TEXT, "text"),
        (Kinds::ARRAY, "array"),
        (Kinds::OBJECT, "object"),
        (Kinds::FUNCTION, "function"),
    ];
    let kinds = kinds.into_iter().filter(|(kind, _)| content.kinds().has(*kind)).map(|(_, name)| name.to_string());
    let all: Vec<_> = atoms.chain(kinds).chain(content.classes().iter().map(ToString::to_string)).chain(shape).collect();

    if all.is_empty() { "nothing".into() } else { all.join("|") }
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Content => "content".into(),
        Key::Int(number) => number.to_string(),
        Key::Text(name) => text(&RealValue::Text(name.clone()), 1),
    }
}
