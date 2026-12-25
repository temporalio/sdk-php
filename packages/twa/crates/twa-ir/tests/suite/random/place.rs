use super::interpret::{Interpreter, Run, Stop};
use super::snapshots::Frame;
use super::value::{ABSENT, Real};
use twa_ir::graph::{Base, Constant, Key, Link, Nothing, Operand, Place, Site};

pub enum New {
    Through(usize, Real),
    Replace(Real),
    Remove,
    Refer(Real),
    Keep,
}

type Change<'c, 'a> = &'c mut dyn FnMut(&mut Interpreter<'a>, Real) -> New;

impl<'a> Interpreter<'a> {
    fn key(&mut self, operand: &Operand, frame: &Frame) -> Run<Key> {
        Ok(match self.read(operand, frame)? {
            Real::Constant(Constant::Int(number)) => Key::Int(number),
            Real::Constant(Constant::Text(text)) => Key::Text(text),
            _ => Key::text("?"),
        })
    }

    fn base(&mut self, base: &Base<Nothing>, frame: &Frame) -> Run<Real> {
        match base {
            Base::Slot(slot) => Ok(frame.slots[*slot].clone()),
            Base::Global(name) => {
                let id = self.globals.get(&**name).copied().unwrap_or_else(|| {
                    let id = self.thing(None, "global");
                    self.things[id].fields.insert(Key::Content, Real::Constant(Constant::Null));
                    self.globals.insert(name.to_string(), id);

                    id
                });

                Ok(Real::Cell(id))
            }
            Base::Value(value) => self.read(value, frame),
            Base::Late(late) => match *late {},
        }
    }

    fn field(&self, container: &Real, key: &Key) -> Real {
        match container {
            Real::Object(id) => self.things[*id].fields.get(key).cloned().unwrap_or(ABSENT),
            _ => ABSENT,
        }
    }

    pub fn index(&mut self, container: &Real, key: &Key) -> Run<Real> {
        Ok(match container {
            Real::Array(items, _) => items.get(key).cloned().unwrap_or(ABSENT),
            Real::Constant(Constant::Text(text)) if matches!(key, Key::Int(_)) => Real::Constant(Constant::Text(text.clone())),
            Real::Object(_) | Real::Coroutine(_) => self.unknown(vec![container.clone()])?,
            _ => ABSENT,
        })
    }

    pub fn load(&mut self, place: &Place<Nothing>, frame: &Frame) -> Run<Real> {
        let base = self.base(&place.base, frame)?;
        let mut value = self.dereference(base)?;
        for link in &place.links {
            let raw = match link {
                Link::Index(key) => {
                    let key = self.key(key, frame)?;

                    self.index(&value, &key)?
                }
                Link::Field(key) => {
                    let key = self.key(key, frame)?;

                    self.field(&value, &key)
                }
                Link::Append => return Err(Stop::End),
            };
            value = self.dereference(raw)?;
        }

        Ok(value)
    }

    pub fn assigned(old: Real, value: Real) -> New {
        match old {
            Real::Cell(id) => New::Through(id, value),
            _ => New::Replace(value),
        }
    }

    pub fn referred(&mut self, old: Real, site: Site) -> New {
        if matches!(old, Real::Cell(_)) {
            return New::Refer(old);
        }
        let id = self.thing(Some(site), "cell");
        self.things[id].fields.insert(Key::Content, if old == ABSENT { Real::Constant(Constant::Null) } else { old });

        New::Refer(Real::Cell(id))
    }

    pub fn change(&mut self, place: &Place<Nothing>, frame: &mut Frame, _: Site, change: Change<'_, 'a>) -> Run<Real> {
        let raw = self.base(&place.base, frame)?;
        let (new, result) = self.update(raw.clone(), &place.links, frame, change)?;
        match (&place.base, new) {
            (Base::Slot(slot), New::Replace(value) | New::Refer(value)) => frame.slots[*slot] = value,
            (_, New::Keep) => {}
            (Base::Slot(slot), New::Remove) => frame.slots[*slot] = ABSENT,
            (_, New::Through(id, value)) => self.write_through(id, value),
            (Base::Global(_), New::Replace(value) | New::Refer(value)) if value != raw => self.store_content(&raw, value),
            (Base::Global(_), New::Remove) => self.store_content(&raw, ABSENT),
            (Base::Value(Operand::Register(register)), New::Replace(value) | New::Refer(value)) if !place.links.is_empty() => {
                frame.registers.insert(*register, value);
            }
            (Base::Value(Operand::Register(register)), New::Remove) => drop(frame.registers.remove(register)),
            (Base::Global(_) | Base::Value(_), _) => {}
            (Base::Late(late), _) => match *late {},
        }

        if std::mem::take(&mut self.is_refused) { Err(self.error()) } else { Ok(result) }
    }

    fn write_through(&mut self, id: usize, value: Real) {
        let mut id = id;
        for _ in 0..4 {
            match self.things[id].fields.get(&Key::Content) {
                Some(Real::Cell(inner)) => id = *inner,
                _ => {
                    self.things[id].fields.insert(Key::Content, value);

                    return;
                }
            }
        }
        self.budget = 0;
    }

    fn store_content(&mut self, cell: &Real, value: Real) {
        if let Real::Cell(id) = cell {
            self.things[*id].fields.insert(Key::Content, value);
        }
    }

    fn update(&mut self, raw: Real, links: &[Link], frame: &Frame, change: Change<'_, 'a>) -> Run<(New, Real)> {
        let Some((link, rest)) = links.split_first() else {
            let new = change(self, raw);
            let result = match &new {
                New::Refer(value) | New::Replace(value) | New::Through(_, value) => value.clone(),
                New::Remove | New::Keep => ABSENT,
            };

            return Ok((new, result));
        };
        let container = self.dereference(raw.clone())?;
        let (new, result) = self.update_direct(container.clone(), link, rest, frame, change)?;
        let new = match new {
            Some(value) => Self::assigned(raw, value),
            None => New::Keep,
        };

        Ok((new, result))
    }

    fn update_direct(&mut self, container: Real, link: &Link, rest: &[Link], frame: &Frame, change: Change<'_, 'a>) -> Run<(Option<Real>, Real)> {
        if Self::is_refused(&container, link) && self.numbers.is_one_of(2) {
            self.is_refused = true;

            return Ok((None, ABSENT));
        }
        if let Link::Field(key) = link {
            let key = self.key(key, frame)?;
            let old = self.field(&container, &key);
            let (new, result) = self.update(old, rest, frame, change)?;
            let new = self.settled(new, rest);
            if let Real::Object(id) = &container {
                match new {
                    Some(Some(value)) => drop(self.things[*id].fields.insert(key, value)),
                    Some(None) => drop(self.things[*id].fields.remove(&key)),
                    None => {}
                }
            }

            return Ok((None, result));
        }
        let key = match link {
            Link::Index(key) => Some(self.key(key, frame)?),
            _ => None,
        };
        if matches!(container, Real::Object(_) | Real::Coroutine(_)) {
            self.unknown(vec![container.clone()])?;
        }
        let old = match (&container, &key) {
            (Real::Object(_) | Real::Coroutine(_), _) | (_, None) => ABSENT,
            (container, Some(key)) => self.index(container, key)?,
        };
        let is_absent = old == ABSENT;
        let (new, result) = self.update(old, rest, frame, change)?;
        let is_new = is_absent && matches!(new, New::Keep);
        let created = if rest.is_empty() || self.removes { ABSENT } else { Real::Constant(Constant::Null) };
        let item = if is_new { Some(Some(created)) } else { self.settled(new, rest) };
        let Some(item) = item else { return Ok((None, result)) };
        if self.removes && item == Some(ABSENT) {
            return Ok((None, result));
        }
        let (mut items, mut next) = match &container {
            Real::Array(items, next) => (items.clone(), *next),
            Real::Constant(Constant::Null | Constant::Absent) if !self.removes => Default::default(),
            _ => {
                self.outside.extend(item.filter(|_| matches!(container, Real::Object(_) | Real::Coroutine(_))));

                return Ok((None, result));
            }
        };
        match (key, item) {
            (Some(key), Some(item)) => {
                if let Key::Int(number) = key {
                    next = next.max(number + 1);
                }
                items.insert(key, item);
            }
            (Some(key), None) => drop(items.remove(&key)),
            (None, Some(item)) => {
                items.insert(Key::Int(next), item);
                next += 1;
            }
            (None, None) => {}
        }

        let array = Real::Array(items, next);

        if array.size() > super::interpret::SIZE { Err(Stop::End) } else { Ok((Some(array), result)) }
    }

    fn is_refused(container: &Real, link: &Link) -> bool {
        match (container, link) {
            (Real::Object(_), _) => false,
            (Real::Constant(constant), Link::Index(_) | Link::Append) => !matches!(constant, Constant::Null | Constant::Absent | Constant::Bool(false)),
            (Real::Array(..) | Real::Coroutine(_), Link::Index(_) | Link::Append) => false,
            _ => true,
        }
    }

    fn settled(&mut self, new: New, _: &[Link]) -> Option<Option<Real>> {
        match new {
            New::Replace(value) | New::Refer(value) => Some(Some(value)),
            New::Remove => Some(None),
            New::Keep => None,
            New::Through(id, value) => {
                self.write_through(id, value);

                None
            }
        }
    }
}
