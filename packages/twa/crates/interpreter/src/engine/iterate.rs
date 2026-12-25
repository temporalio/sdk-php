use super::frame::{Frame, Held};
use super::object::{Field, Instance, Number, title};
use super::property::Found;
use super::{Engine, Outcome};
use crate::value::{Array, Cell, Key, Object, Slot, Value};
use std::cell::RefCell;
use std::rc::Rc;
use twa_php::language::Mode;
use twa_php::late::{Iteration, Passed};

pub enum Iterator {
    Nothing,
    Items { array: Rc<Array>, next: usize },
    Shared { cell: Cell, next: usize, last: Option<(Key, Option<Cell>)>, count: usize },
    Fields { object: Object, names: Vec<Key>, next: usize },
    Object { object: Object, is_started: bool, number: Number },
}

const NOT_ITERABLE: &str = "foreach() argument must be of type array|object";

impl Engine<'_> {
    pub fn iterate(&mut self, frame: &mut Frame, iteration: Iteration, passed: &Passed) -> Outcome<Held> {
        if matches!(iteration, Iteration::Start | Iteration::StartShared) {
            let iterator = self.start(frame, iteration == Iteration::StartShared, passed)?;

            return Ok(Held::Iterator(Rc::new(RefCell::new(iterator))));
        }
        let Passed::Value(operand) = passed else { return Err(self.unknown("Foreach", "no iterator")) };
        let Held::Iterator(iterator) = self.held(frame, operand)? else { return Err(self.unknown("Foreach", "no iterator")) };
        match iteration {
            Iteration::Next => self.advance(&iterator).map(|is_valid| Held::Value(Value::Bool(is_valid))),
            Iteration::Item => self.item(&iterator).map(|slot| Held::Value(slot.value())),
            Iteration::SharedItem => self.shared_item(&iterator),
            Iteration::Key => self.item_key(&iterator).map(Held::Value),
            Iteration::Start | Iteration::StartShared => Ok(Held::Empty),
        }
    }

    fn start(&mut self, frame: &mut Frame, is_shared: bool, passed: &Passed) -> Outcome<Iterator> {
        let held = match passed {
            Passed::Place(place) => self.refer(frame, place)?,
            Passed::Value(operand) | Passed::Result(operand) | Passed::Temporary(operand) | Passed::Spread(operand) => self.held(frame, operand)?,
        };

        self.start_from(held, is_shared)
    }

    fn start_from(&mut self, held: Held, is_shared: bool) -> Outcome<Iterator> {
        let value = held.value();
        match (&value, is_shared) {
            (Value::Array(_), true) => {
                let cell = if let Held::Cell(cell) = held { cell } else { crate::value::cell(value) };

                Ok(Iterator::Shared { cell, next: 0, last: None, count: 0 })
            }
            (Value::Object(object), true) if object.class.is_named("IteratorAggregate") => {
                let inner = self.inner_iterator(object)?;

                self.start_from(Held::Value(Value::Object(inner)), is_shared)
            }
            (Value::Object(object), true) if object.class.is_named("Traversable") => match object.generator() {
                Some(generator) if !generator.shares => {
                    Err(self.throw("Exception", "You can only iterate a generator by-reference if it declared that it yields by-reference"))
                }
                Some(_) => self.iterator_of(&value, NOT_ITERABLE),
                None => Err(self.error("An iterator cannot be used with foreach by reference")),
            },
            _ => self.iterator_of(&value, NOT_ITERABLE),
        }
    }

    pub fn iterator_of(&mut self, value: &Value, message: &str) -> Outcome<Iterator> {
        match value {
            Value::Array(array) => Ok(Iterator::Items { array: array.clone(), next: 0 }),
            Value::Object(object) if object.class.is_named("Traversable") => {
                let object = self.inner_iterator(object)?;
                if object.generator().is_some_and(|generator| generator.is_done()) {
                    return Err(self.throw("Exception", "Cannot traverse an already closed generator"));
                }
                let number = Number::take();
                self.call_iterator(&object, "rewind")?;

                Ok(Iterator::Object { object, is_started: false, number })
            }
            Value::Object(object) => {
                let names = self.visible_names(object);
                let is_unclear = |(position, name): (usize, &Key)| names[..position].contains(name) || name.bytes().starts_with(b"\0");
                if names.iter().enumerate().any(is_unclear) {
                    return Err(self.unknown("Foreach", "an object with two properties of one name"));
                }

                Ok(Iterator::Fields { object: object.clone(), names, next: 0 })
            }
            Value::Unknown(unknown) => Err(self.unknown_value(unknown)),
            value => {
                self.warn(format!("{message}, {} given", value.value_name()))?;

                Ok(Iterator::Nothing)
            }
        }
    }

    fn inner_iterator(&mut self, object: &Object) -> Outcome<Object> {
        let mut object = object.clone();
        while object.class.is_named("IteratorAggregate") {
            let owner = title(&object.class.name).to_owned();
            match self.call_method(&object, "getiterator", vec![])? {
                Value::Object(inner) if inner.class.is_named("Traversable") => object = inner,
                _ => {
                    return Err(
                        self.throw("Exception", format!("Objects returned by {owner}::getIterator() must be traversable or implement interface Iterator"))
                    );
                }
            }
        }

        Ok(object)
    }

    pub fn call_iterator(&mut self, object: &Object, name: &str) -> Outcome<Held> {
        let Some(method) = object.class.method(name).cloned() else { return Err(self.unknown("Foreach", "an iterator without its methods")) };
        if let Some(generator) = object.generator() {
            return match name {
                "current" => self.generator_current(&generator),
                name => self.generator_method(object, name, None).map(Held::Value),
            };
        }

        self.invoke_method(object, &method, vec![].into())
    }

    fn visible_names(&self, object: &Instance) -> Vec<Key> {
        let mut names = vec![];
        for (position, property) in object.class.slots.iter().enumerate() {
            let is_shown = matches!(self.find_property(&object.class, &property.name), Found::Slot(found) if found == position);
            let is_readable = !property.is_virtual || property.get.is_some();
            let is_absent = !property.is_virtual && !matches!(object.fields.borrow()[position], Field::Set(_));
            if is_shown && is_readable && !is_absent {
                names.push(Key::Text(property.name.as_bytes().into()));
            }
        }
        names.extend(object.extra.borrow().items.keys().cloned());

        names
    }

    fn advance(&mut self, iterator: &RefCell<Iterator>) -> Outcome<bool> {
        let object = match &mut *iterator.borrow_mut() {
            Iterator::Nothing => return Ok(false),
            Iterator::Items { array, next } => {
                *next += 1;

                return Ok(*next <= array.items.len());
            }
            Iterator::Shared { cell, next, last, count } => {
                let value = cell.borrow();
                let position = if let Value::Array(array) = &*value { following(array, *next, last.as_ref(), *count) } else { None };
                let (Value::Array(array), Some(position)) = (&*value, position) else {
                    drop(value);

                    return Err(self.unknown("Foreach", "another change of the array than a new last element"));
                };
                (*next, *count) = (position + 1, array.items.len());
                *last = array.items.get_index(position).map(|(key, _)| (key.clone(), None));

                return Ok(last.is_some());
            }
            Iterator::Fields { object, names, .. } if self.visible_names(object) != *names => {
                return Err(self.unknown("Foreach", "an object that gets or loses a property"));
            }
            Iterator::Fields { object, names, next } => {
                while let Some(name) = names.get(*next) {
                    *next += 1;
                    let is_present = match self.find_property(&object.class, &String::from_utf8_lossy(&name.bytes())) {
                        Found::Slot(position) => object.class.slots[position].is_virtual || matches!(object.fields.borrow()[position], Field::Set(_)),
                        _ => object.extra.borrow().items.contains_key(name),
                    };
                    if is_present {
                        return Ok(true);
                    }
                }

                return Ok(false);
            }
            Iterator::Object { object, is_started, .. } => (object.clone(), std::mem::replace(is_started, true)),
        };
        let (object, is_started) = object;
        if is_started {
            self.call_iterator(&object, "next")?;
        }
        let valid = self.call_iterator(&object, "valid")?.into_value();

        self.truth(&valid)
    }

    fn item(&mut self, iterator: &RefCell<Iterator>) -> Outcome<Slot> {
        let object = match &*iterator.borrow() {
            Iterator::Nothing => return Ok(Slot::Value(Value::Null)),
            Iterator::Items { array, next } => return Ok(array.items[*next - 1].clone()),
            Iterator::Shared { cell, last, .. } => {
                let found = Self::array_of(&cell.borrow()).zip(last.as_ref()).and_then(|(array, (key, _))| array.get(key));

                return Ok(Slot::Value(found.unwrap_or(Value::Null)));
            }
            Iterator::Fields { object, names, next } => (object.clone(), Some(names[*next - 1].clone())),
            Iterator::Object { object, .. } => (object.clone(), None),
        };
        match object {
            (object, Some(name)) => {
                let name = String::from_utf8_lossy(&name.bytes()).into();

                self.object_property(&object, &name, Mode::Value).map(Slot::Value)
            }
            (object, None) => self.call_iterator(&object, "current").map(|held| Slot::Value(held.into_value())),
        }
    }

    fn shared_item(&mut self, iterator: &RefCell<Iterator>) -> Outcome<Held> {
        let object = match &mut *iterator.borrow_mut() {
            Iterator::Shared { cell, last: Some((key, element)), .. } => {
                let mut value = cell.borrow_mut();
                let Value::Array(array) = &mut *value else { return Ok(Held::Empty) };

                *element = Rc::make_mut(array).items.get_mut(&*key).map(Slot::refer);

                return Ok(element.clone().map_or(Held::Empty, Held::Cell));
            }
            Iterator::Fields { object, names, next } => (object.clone(), Some(names[*next - 1].clone())),
            Iterator::Object { object, .. } => (object.clone(), None),
            Iterator::Items { .. } | Iterator::Shared { .. } | Iterator::Nothing => return Ok(Held::Empty),
        };
        match object {
            (object, Some(name)) => {
                let name = String::from_utf8_lossy(&name.bytes()).into();
                let is_limited = |property: &std::rc::Rc<super::object::Property>| {
                    property.is_hooked() || property.flags.is_readonly || property.flags.write_visibility.is_some()
                };
                if object.class.properties.get(&name).is_some_and(|position| is_limited(&object.class.slots[*position])) {
                    return Err(self.unknown("Foreach", "a reference to a property with hooks or a write limit"));
                }

                self.property_cell(&object, &name).map(Held::Cell)
            }
            (object, None) => self.call_iterator(&object, "current"),
        }
    }

    fn item_key(&mut self, iterator: &RefCell<Iterator>) -> Outcome<Value> {
        let object = match &*iterator.borrow() {
            Iterator::Nothing => return Ok(Value::Null),
            Iterator::Items { array, next } => return Ok(array.items.get_index(*next - 1).map_or(Value::Null, |(key, _)| key.value())),
            Iterator::Shared { last, .. } => return Ok(last.as_ref().map_or(Value::Null, |(key, _)| key.value())),
            Iterator::Fields { names, next, .. } => return Ok(names[*next - 1].value()),
            Iterator::Object { object, .. } => object.clone(),
        };

        self.call_iterator(&object, "key").map(Held::into_value)
    }

    pub fn properties_of(&mut self, value: &Value) -> Outcome<Array> {
        let iterator = RefCell::new(self.iterator_of(value, NOT_ITERABLE)?);
        let mut result = Array::default();
        while self.advance(&iterator)? {
            let item = self.item(&iterator)?;
            match self.item_key(&iterator)? {
                Value::Int(number) => result.insert(Key::Int(number), item),
                Value::Text(name) => result.insert(Key::Text(name), item),
                _ => return Err(self.unknown("Foreach", "a key that is no property")),
            }
        }

        Ok(result)
    }

    pub fn elements(&mut self, value: &Value, class: &str) -> Outcome<Vec<(Value, Slot)>> {
        match value {
            Value::Array(array) => return Ok(array.items.iter().map(|(key, slot)| (key.value(), slot.clone())).collect()),
            Value::Object(object) if object.class.is_named("Traversable") => {}
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
            _ => return Err(self.throw(class, format!("Only arrays and Traversables can be unpacked, {} given", value.value_name()))),
        }
        let iterator = RefCell::new(self.iterator_of(value, NOT_ITERABLE)?);
        let mut result = vec![];
        while self.advance(&iterator)? {
            let item = self.item(&iterator)?;
            result.push((self.item_key(&iterator)?, item));
        }

        Ok(result)
    }
}

fn following(array: &Array, next: usize, last: Option<&(Key, Option<Cell>)>, count: usize) -> Option<usize> {
    let Some((key, element)) = last else { return Some(next) };
    match array.items.get_full(key) {
        Some((position, _, Slot::Reference(cell))) => {
            let is_same = element.as_ref().is_some_and(|element| Rc::ptr_eq(element, cell));

            (is_same && position + 1 == next).then_some(next)
        }
        Some(_) => None,
        None => (array.items.len() + 1 == count).then(|| next - 1),
    }
}
