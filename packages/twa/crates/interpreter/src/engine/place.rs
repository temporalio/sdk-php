use super::element::Use;
use super::frame::{Frame, Held};
use super::object::{Field, StaticState, title};
use super::{Engine, Outcome};
use crate::value::{Array, Cell, Key, Name, Object, Slot, Value, cell};
use std::rc::Rc;
use twa_ir::graph::{self, Operand};
use twa_php::language::Mode;
use twa_php::late::{Base, ClassReference, LatePlace, Place};

#[derive(Clone)]
pub enum Link {
    Index(Value),
    Append,
    Field(Name),
}

pub enum Write {
    Value(Value),
    Bind(Cell),
    Refer,
    Unset,
}

pub enum Root {
    Cell(Cell),
    Field(Object, usize),
    Extra(Object, Key),
    Temporary(Value),
}

enum Descent {
    Done(Held),
    Key(usize),
    False(usize),
    Object(Object, usize),
    Cell(Cell, usize),
    Text(usize),
    Full,
    Scalar,
    FieldOf(usize, Value),
}

impl Root {
    fn change<R>(&mut self, change: impl FnOnce(&mut Value) -> R) -> R {
        let on_slot = |slot: &mut Slot, change: &mut dyn FnMut(&mut Value)| match slot {
            Slot::Value(value) => change(value),
            Slot::Reference(cell) => change(&mut cell.borrow_mut()),
        };
        let (mut change, mut result) = (Some(change), None);
        let mut once = |value: &mut Value| result = change.take().map(|change| change(value));
        match self {
            Self::Cell(cell) => once(&mut cell.borrow_mut()),
            Self::Temporary(value) => once(value),
            Self::Field(object, position) => {
                if let Field::Set(slot) = &mut object.fields.borrow_mut()[*position] {
                    on_slot(slot, &mut once);
                }
            }
            Self::Extra(object, key) => {
                if let Some(slot) = object.extra.borrow_mut().items.get_mut(key) {
                    on_slot(slot, &mut once);
                }
            }
        }

        result.expect("the root of a place exists")
    }
}

fn simple_key(value: &Value) -> Option<Key> {
    match value {
        Value::Int(number) => Some(Key::Int(*number)),
        Value::Text(text) => Some(Key::text(text)),
        _ => None,
    }
}

fn finish(slot: &mut Slot, write: &Write) -> Held {
    match write {
        Write::Value(value) => {
            slot.set(value.clone());

            Held::Value(value.clone())
        }
        Write::Bind(cell) => {
            *slot = Slot::Reference(cell.clone());

            Held::Empty
        }
        Write::Refer => Held::Cell(slot.refer()),
        Write::Unset => Held::Empty,
    }
}

fn descend(current: &mut Value, links: &[Link], position: usize, write: &Write) -> Descent {
    let is_unset = matches!(write, Write::Unset);
    let link = &links[position];
    let is_last = position + 1 == links.len();
    match (&mut *current, link) {
        (Value::Object(object), _) => return Descent::Object(object.clone(), position),
        (_, Link::Field(_)) => return if is_unset { Descent::Done(Held::Empty) } else { Descent::FieldOf(position, current.clone()) },
        (Value::Null, _) if is_unset => return Descent::Done(Held::Empty),
        (Value::Null, _) => *current = Array::default().into(),
        (Value::Bool(false), _) => return Descent::False(position),
        (Value::Text(_), _) => return Descent::Text(position),
        (Value::Bool(true) | Value::Int(_) | Value::Float(_) | Value::Unknown(_), _) => return Descent::Scalar,
        (Value::Array(_), _) => {}
    }
    let Value::Array(array) = current else { return Descent::Scalar };
    let key = match link {
        Link::Index(index) => match simple_key(index) {
            Some(key) => Some(key),
            None => return Descent::Key(position),
        },
        _ => None,
    };
    if is_unset {
        let Some(key) = key else { return Descent::Done(Held::Empty) };
        if !array.items.contains_key(&key) {
            return Descent::Done(Held::Empty);
        }
        if is_last {
            Rc::make_mut(array).remove(&key);

            return Descent::Done(Held::Empty);
        }

        return enter(Rc::make_mut(array), &key, links, position, write);
    }
    let array = Rc::make_mut(array);
    let key = match key {
        Some(key) => {
            if !array.items.contains_key(&key) {
                array.insert(key.clone(), Slot::Value(Value::Null));
            }

            key
        }
        None => {
            if !array.push(Slot::Value(Value::Null)) {
                return Descent::Full;
            }

            array.items.last().map_or(Key::Int(0), |(key, _)| key.clone())
        }
    };
    if let (true, Write::Value(_), Slot::Reference(cell)) = (is_last, write, &array.items[&key]) {
        return Descent::Cell(cell.clone(), links.len());
    }
    if is_last {
        return Descent::Done(finish(&mut array.items[&key], write));
    }

    enter(array, &key, links, position, write)
}

fn enter(array: &mut Array, key: &Key, links: &[Link], position: usize, write: &Write) -> Descent {
    let slot = &mut array.items[key];
    if slot.is_reference() {
        return Descent::Cell(slot.refer(), position + 1);
    }
    match slot {
        Slot::Value(value) => descend(value, links, position + 1, write),
        Slot::Reference(cell) => Descent::Cell(cell.clone(), position + 1),
    }
}

impl Engine<'_> {
    fn step_of(&mut self, frame: &Frame, link: &graph::Link) -> Outcome<Link> {
        Ok(match link {
            graph::Link::Index(operand) => Link::Index(self.operand(frame, operand)?),
            graph::Link::Append => Link::Append,
            graph::Link::Field(operand) => {
                let name = self.operand(frame, operand)?;

                Link::Field(self.name_of(&name)?)
            }
        })
    }

    pub fn links(&mut self, frame: &Frame, place: &Place) -> Outcome<Vec<Link>> {
        place.links.iter().map(|link| self.step_of(frame, link)).collect()
    }

    pub fn load(&mut self, frame: &Frame, place: &Place, mode: Mode) -> Outcome<Held> {
        let mode = if mode == Mode::Property { Mode::Value } else { mode };
        if matches!(mode, Mode::Raw | Mode::Exists) {
            let found = match &place.base {
                Base::Slot(slot) => frame.find(*slot),
                Base::Late(LatePlace::Permanent(name)) => self.permanent(frame, name),
                _ => return Err(self.unknown("Load", "a raw read of this place")),
            };
            let found = found.map(|cell| cell.borrow().clone());

            return Ok(if mode == Mode::Raw { found.map_or(Held::Empty, Held::Value) } else { Held::Value(Value::Bool(found.is_some())) });
        }
        let inner = match mode {
            Mode::Quiet | Mode::IsSet | Mode::IsEmpty => Mode::Quiet,
            Mode::Update | Mode::Step => Mode::Update,
            _ => Mode::Value,
        };
        let mut value = self.base_value(frame, &place.base, if place.links.is_empty() { mode } else { inner })?;
        for (position, link) in place.links.iter().enumerate() {
            let is_last = position + 1 == place.links.len();
            let mode = if is_last { mode } else { inner };
            let is_object = matches!(value, Value::Object(_));
            let is_element = !matches!(link, graph::Link::Field(_));
            if is_object && is_element && mode == Mode::Step {
                return Err(self.unknown("ArrayAccess", "an increment of an element of an object"));
            }
            if is_object && frame.activation.is_hidden && (is_element || !matches!(&value, Value::Object(object) if self.case_name(object).is_some())) {
                return Err(self.unknown("Access", "a part of an object in a constant expression"));
            }
            let steps = self.steps;
            value = match self.step_of(frame, link)? {
                Link::Index(index) => self.element(&value, &index, mode)?,
                Link::Field(name) if !is_last && inner == Mode::Update && !matches!(value, Value::Object(_) | Value::Unknown(_)) => {
                    return Err(self.error(format!("Attempt to modify property \"{name}\" on {}", value.value_name())));
                }
                Link::Field(name) => self.property(&value, &name, mode)?,
                Link::Append if matches!(mode, Mode::Update | Mode::Step) => match &value {
                    Value::Object(object) => self.offset_get(object, None, mode)?,
                    Value::Text(_) => return Err(self.unknown("ArrayAccess", "a change of a part of a text")),
                    _ => Value::Null,
                },
                Link::Append => return Err(self.unknown("ArrayAppend", "a read of a new element")),
            };
            if !is_last && inner == Mode::Update && steps != self.steps {
                return Err(self.unknown("Access", "a container from a call that a change reads two times"));
            }
        }

        Ok(Held::Value(self.judged(value, mode)))
    }

    fn permanent(&self, frame: &Frame, name: &Name) -> Option<Cell> {
        match &frame.activation.function {
            Some(function) => function.statics.borrow().get(name).cloned(),
            None => self.main_statics.borrow().get(name).cloned(),
        }
    }

    fn require_permanent(&self, frame: &Frame, name: &Name) -> Cell {
        let statics = frame.activation.function.as_ref().map_or(&self.main_statics, |function| &function.statics);

        statics.borrow_mut().entry(name.clone()).or_insert_with(|| cell(Value::Null)).clone()
    }

    fn base_value(&mut self, frame: &Frame, base: &Base, mode: Mode) -> Outcome<Value> {
        let warns = matches!(mode, Mode::Value | Mode::Update | Mode::Step);
        let read = |cell: Cell| cell.borrow().clone();
        match base {
            Base::Slot(slot) if warns => self.slot(frame, *slot),
            Base::Slot(slot) => Ok(frame.find(*slot).map_or(Value::Null, read)),
            Base::Value(operand) => self.operand(frame, operand),
            Base::Global(name) => {
                let found = self.globals.borrow().cells.get(name).cloned().flatten();

                found.map(read).ok_or_else(|| self.unknown("Variable", format!("the global variable ${name} of the environment")))
            }
            Base::Late(LatePlace::NamedSlot(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;
                match frame.find_named(&name) {
                    Some(cell) => Ok(read(cell)),
                    None if &*name == "this" && frame.activation.this.is_some() => Ok(Value::Object(frame.activation.this.clone().unwrap())),
                    None if warns => self.undefined(&name),
                    None => Ok(Value::Null),
                }
            }
            Base::Late(LatePlace::Global(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;
                let found = self.globals.borrow().cells.get(&name).cloned().flatten();
                if found.is_none() && warns {
                    self.warn(format!("Undefined global variable ${name}"))?;
                }

                Ok(found.map_or(Value::Null, read))
            }
            Base::Late(LatePlace::Globals) => {
                let mut array = Array::default();
                for (name, cell) in &self.globals.borrow().cells {
                    if let Some(cell) = cell {
                        let slot = if Rc::strong_count(cell) > 1 { Slot::Reference(cell.clone()) } else { Slot::Value(cell.borrow().clone()) };
                        array.insert(Key::text(name.as_bytes()), slot);
                    }
                }

                Ok(array.into())
            }
            Base::Late(LatePlace::Permanent(name)) => Ok(self.permanent(frame, name).map_or(Value::Null, read)),
            Base::Late(LatePlace::ClassField { class, name }) => {
                let name = self.operand(frame, name)?;
                let name = self.name_of(&name)?;
                let class = self.class_of(frame, class)?;
                let found = self.static_property(&class, &name, warns)?;
                let Some(property) = found else { return Ok(Value::Null) };
                let state = match &*property.state.borrow() {
                    StaticState::Ready(cell) => Some(cell.borrow().clone()),
                    StaticState::Pending | StaticState::Uninitialized => None,
                };
                match state {
                    Some(value) => Ok(value),
                    None if warns => {
                        let (owner, name) = (&property.property.owner, &property.property.name);

                        Err(self.error(format!("Typed static property {owner}::${name} must not be accessed before initialization")))
                    }
                    None => Ok(Value::Null),
                }
            }
        }
    }

    fn base_cell(&mut self, frame: &Frame, base: &Base) -> Outcome<Cell> {
        match base {
            Base::Slot(slot) => {
                if &*frame.routine.slots[*slot] == "this" && frame.find(*slot).is_none() {
                    return self.undefined("this").map(cell);
                }

                Ok(frame.require(*slot))
            }
            Base::Global(name) => Ok(self.require_global(name)),
            Base::Value(operand) => match operand {
                Operand::Register(register) => Ok(match &frame.registers[*register] {
                    Held::Cell(cell) => cell.clone(),
                    held => cell(held.value()),
                }),
                operand => self.operand(frame, operand).map(cell),
            },
            Base::Late(LatePlace::NamedSlot(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;
                if &*name == "this" {
                    return Err(self.error("Cannot re-assign $this"));
                }

                Ok(frame.require_named(&name))
            }
            Base::Late(LatePlace::Global(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;

                Ok(self.require_global(&name))
            }
            Base::Late(LatePlace::Globals) => Err(self.unknown("Variable", "a write to all global variables")),
            Base::Late(LatePlace::Permanent(name)) => Ok(self.require_permanent(frame, name)),
            Base::Late(LatePlace::ClassField { class, name }) => {
                let name = self.operand(frame, name)?;
                let name = self.name_of(&name)?;
                let class = self.class_of(frame, class)?;
                let Some(property) = self.static_property(&class, &name, true)? else { return Ok(cell(Value::Null)) };
                let mut state = property.state.borrow_mut();
                if !matches!(*state, StaticState::Ready(_)) {
                    *state = StaticState::Ready(cell(Value::Null));
                }
                match &*state {
                    StaticState::Ready(found) => {
                        self.hold_type(found, &property.property);

                        Ok(found.clone())
                    }
                    StaticState::Pending | StaticState::Uninitialized => Ok(cell(Value::Null)),
                }
            }
        }
    }

    pub fn require_global(&self, name: &Name) -> Cell {
        let mut globals = self.globals.borrow_mut();

        globals.cells.entry(name.clone()).or_default().get_or_insert_with(|| cell(Value::Null)).clone()
    }

    pub fn store(&mut self, frame: &mut Frame, place: &Place, links: Vec<Link>, value: Value) -> Outcome<Value> {
        if links.is_empty() {
            if let Base::Late(LatePlace::ClassField { class, name }) = &place.base {
                let name = self.operand(frame, name)?;
                let name = self.name_of(&name)?;
                let class = self.class_of(frame, class)?;

                return self.assign_static(&class, &name, value);
            }
            let cell = self.base_cell(frame, &place.base)?;

            return self.assign_cell(&cell, value);
        }

        self.change(frame, place, links, Write::Value(value)).map(Held::into_value)
    }

    pub fn refer(&mut self, frame: &mut Frame, place: &Place) -> Outcome<Held> {
        let links = self.links(frame, place)?;
        if links.is_empty() {
            if let Base::Slot(slot) = &place.base
                && &*frame.routine.slots[*slot] == "this"
            {
                return self.slot(frame, *slot).map(|value| Held::Cell(cell(value)));
            }
            if let Base::Value(Operand::Register(register)) = &place.base
                && let Held::Value(value) = &frame.registers[*register]
            {
                let value = value.clone();
                return Ok(Held::Value(value));
            }

            let cell = self.base_cell(frame, &place.base)?;
            if Rc::weak_count(&cell) == 0 {
                self.references.push(Rc::downgrade(&cell));
            }

            return Ok(Held::Cell(cell));
        }

        self.change(frame, place, links, Write::Refer)
    }

    pub fn bind(&mut self, frame: &mut Frame, place: &Place, held: Held) -> Outcome<Held> {
        let is_shared = matches!(held, Held::Cell(_));
        let bound = if let Held::Cell(cell) = held { cell } else { cell(held.into_value()) };
        let links = self.links(frame, place)?;
        if !links.is_empty() {
            self.change(frame, place, links, Write::Bind(bound.clone()))?;
        }
        if !is_shared {
            self.note("Only variables should be assigned by reference")?;
        }
        if !place.links.is_empty() {
            return Ok(Held::Cell(bound));
        }
        let value = Held::Cell(bound.clone());
        let old = match &place.base {
            Base::Slot(slot) => frame.bind(*slot, Some(bound)),
            Base::Late(LatePlace::NamedSlot(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;

                frame.bind_named(&name, Some(bound))
            }
            Base::Late(LatePlace::Global(operand)) => {
                let name = self.operand(frame, operand)?;
                let name = self.name_of(&name)?;

                self.globals.borrow_mut().cells.insert(name, Some(bound)).flatten()
            }
            Base::Late(LatePlace::ClassField { class, name }) => {
                let name = self.operand(frame, name)?;
                let name = self.name_of(&name)?;
                let class = self.class_of(frame, class)?;
                let Some(property) = self.static_property(&class, &name, true)? else { return Ok(value) };
                if property.property.hint.is_some() {
                    return Err(self.unknown("StaticPropertyAccess", "a reference in a static property with a type"));
                }
                *property.state.borrow_mut() = StaticState::Ready(bound);

                None
            }
            Base::Global(_) | Base::Value(_) | Base::Late(LatePlace::Globals | LatePlace::Permanent(_)) => {
                return Err(self.unknown("Assignment", "a reference in this place"));
            }
        };
        drop(old);

        Ok(value)
    }

    pub fn unset(&mut self, frame: &mut Frame, place: &Place) -> Outcome<()> {
        let links = self.links(frame, place)?;
        if links.is_empty() {
            if let Base::Value(Operand::Register(register)) = &place.base {
                frame.registers[*register] = Held::Empty;
            }
            let old = match &place.base {
                Base::Slot(slot) => {
                    let position = frame.routine.parameters.iter().position(|parameter| parameter.slot == *slot);
                    let mut arguments = frame.activation.arguments.borrow_mut();
                    if let Some(argument) = position.and_then(|position| arguments.get_mut(position)) {
                        *argument = Slot::Value(Value::Null);
                    }

                    frame.bind(*slot, None)
                }
                Base::Late(LatePlace::NamedSlot(operand)) => {
                    let name = self.operand(frame, operand)?;
                    let name = self.name_of(&name)?;
                    if &*name == "this" {
                        return Err(self.error("Cannot unset $this"));
                    }
                    let mut variables = frame.activation.variables.borrow_mut();

                    variables.cells.get_mut(&name).and_then(Option::take)
                }
                Base::Late(LatePlace::Global(operand)) => {
                    let name = self.operand(frame, operand)?;
                    let name = self.name_of(&name)?;

                    self.globals.borrow_mut().cells.get_mut(&name).and_then(Option::take)
                }
                Base::Late(LatePlace::ClassField { class, name }) => {
                    let name = self.operand(frame, name)?;
                    let (class, name) = (self.class_of(frame, class)?, self.name_of(&name)?);

                    return Err(self.error(format!("Attempt to unset static property {}::${name}", title(&class.name))));
                }
                Base::Global(name) => self.globals.borrow_mut().cells.get_mut(name).and_then(Option::take),
                Base::Value(_) | Base::Late(LatePlace::Globals | LatePlace::Permanent(_)) => None,
            };
            drop(old);

            return Ok(());
        }
        if let Base::Slot(slot) = &place.base
            && frame.find(*slot).is_none()
        {
            return self.slot(frame, *slot).map(drop);
        }

        self.change(frame, place, links, Write::Unset).map(drop)
    }

    fn change(&mut self, frame: &mut Frame, place: &Place, links: Vec<Link>, write: Write) -> Outcome<Held> {
        if let Base::Value(Operand::Register(register)) = &place.base
            && let Held::Value(_) = &frame.registers[*register]
        {
            let Held::Value(value) = std::mem::take(&mut frame.registers[*register]) else { return Ok(Held::Empty) };
            if matches!((&write, &value), (Write::Refer, Value::Array(_))) {
                return Err(self.unknown("Assignment", "a reference to a part of a result"));
            }
            let root = cell(value);
            let result = self.walk(Root::Cell(root.clone()), links, write);
            frame.registers[*register] = Held::Value(root.replace(Value::Null));

            return result;
        }
        let takes_array = !matches!(links[0], Link::Field(_)) && !matches!(write, Write::Unset);
        if let (true, Base::Late(LatePlace::ClassField { class, name })) = (takes_array, &place.base) {
            self.check_static_array(frame, class, name)?;
        }
        let root = match &place.base {
            Base::Slot(slot) if matches!(links[0], Link::Field(_)) && &*frame.routine.slots[*slot] != "this" => {
                frame.find(*slot).unwrap_or_else(|| cell(Value::Null))
            }
            base => self.base_cell(frame, base)?,
        };
        if takes_array && matches!(&*root.borrow(), Value::Null | Value::Bool(false)) {
            self.check_new_array(&root)?;
        }
        if matches!(&write, Write::Bind(bound) if Rc::ptr_eq(bound, &root)) {
            return Err(self.unknown("Assignment", "an array that contains itself"));
        }

        self.walk(Root::Cell(root), links, write)
    }

    fn check_static_array(&mut self, frame: &mut Frame, class: &ClassReference, name: &Operand) -> Outcome<()> {
        let name = self.operand(frame, name)?;
        let (class, name) = (self.class_of(frame, class)?, self.name_of(&name)?);
        let Some(own) = self.static_property(&class, &name, false)?.filter(|own| own.property.refuses_array()) else { return Ok(()) };
        self.start_static(own)?;
        let is_empty = match &*own.state.borrow() {
            StaticState::Ready(cell) => matches!(&*cell.borrow(), Value::Null | Value::Bool(false)),
            StaticState::Pending | StaticState::Uninitialized => true,
        };

        if is_empty { Err(self.refused_array(&own.property)) } else { Ok(()) }
    }

    fn check_new_array(&mut self, root: &Cell) -> Outcome<()> {
        match self.holder_without_arrays(root) {
            Some(property) => Err(self.type_error(format!(
                "Cannot auto-initialize an array inside a reference held by property {}::${} of type {}",
                title(&property.owner),
                property.name,
                property.hint.as_ref().map(ToString::to_string).unwrap_or_default()
            ))),
            None => Ok(()),
        }
    }

    pub fn walk(&mut self, mut root: Root, mut links: Vec<Link>, write: Write) -> Outcome<Held> {
        loop {
            match root.change(|value| descend(value, &links, 0, &write)) {
                Descent::Done(held) => return Ok(held),
                Descent::Cell(cell, position) if position == links.len() && matches!(write, Write::Value(_)) => {
                    let Write::Value(value) = write else { return Ok(Held::Empty) };

                    return self.assign_cell(&cell, value).map(Held::Value);
                }
                Descent::Cell(cell, position) => {
                    root = Root::Cell(cell);
                    links.drain(..position);
                }
                Descent::Key(position) => {
                    let Link::Index(index) = links[position].clone() else { continue };
                    let key = self.key(&index, if matches!(write, Write::Unset) { Use::Unset } else { Use::Access })?;
                    links[position] = Link::Index(key.value());
                }
                Descent::False(position) => {
                    self.deprecate("Automatic conversion of false to array is deprecated")?;
                    if matches!(write, Write::Unset) {
                        return Ok(Held::Empty);
                    }
                    self.replace_at(&mut root, &links[..position], Value::Null);
                }
                Descent::Text(position) => match write {
                    Write::Value(value) if position + 1 == links.len() => return self.write_text(root, &links, position, &value),
                    _ => return Err(self.unknown("ArrayAccess", "a change of a part of a text")),
                },
                Descent::Full => return Err(self.error("Cannot add element to the array as the next element is already occupied")),
                Descent::Scalar => {
                    return Err(self.error(match write {
                        Write::Unset => "Cannot unset offset in a non-array variable",
                        _ => "Cannot use a scalar value as an array",
                    }));
                }
                Descent::FieldOf(position, value) => {
                    let Link::Field(name) = &links[position] else { continue };
                    let is_plain = position + 1 == links.len() && matches!(write, Write::Value(_));
                    let verb = if is_plain { "assign" } else { "modify" };

                    return Err(self.error(format!("Attempt to {verb} property \"{name}\" on {}", value.value_name())));
                }
                Descent::Object(object, position) => {
                    links.drain(..position);
                    if links.len() == 1 {
                        return self.write_member(&object, &links[0], write);
                    }
                    root = self.open_member(&object, &links[0], matches!(write, Write::Unset), !matches!(links[1], Link::Field(_)))?;
                    links.remove(0);
                }
            }
        }
    }

    fn replace_at(&mut self, root: &mut Root, links: &[Link], value: Value) {
        if links.is_empty() {
            root.change(|old| *old = value);
        } else {
            root.change(|old| descend(old, links, 0, &Write::Value(value)));
        }
    }

    fn write_text(&mut self, mut root: Root, links: &[Link], position: usize, value: &Value) -> Outcome<Held> {
        let Link::Index(index) = &links[position] else {
            return Err(self.error("[] operator not supported for strings"));
        };
        let offset = self.string_offset(index)?;
        let text = match value {
            Value::Text(text) => text.clone(),
            value => self.text_of(value)?,
        };
        let mut current = None;
        let probe = |value: &mut Value| current = Some(value.clone());
        let path = &links[..position];
        read_at(&mut root, path, probe);
        let Some(Value::Text(old)) = current else { return Ok(Held::Value(Value::Null)) };
        let place = if offset < 0 { offset + old.len() as i64 } else { offset };
        let Ok(place) = usize::try_from(place) else {
            self.warn(format!("Illegal string offset {offset}"))?;

            return Ok(Held::Value(Value::Null));
        };
        let Some(byte) = text.first().copied() else {
            return Err(self.error("Cannot assign an empty string to a string offset"));
        };
        if text.len() > 1 {
            self.warn("Only the first byte will be assigned to the string offset")?;
        }
        let mut changed = old.to_vec();
        if changed.len() <= place {
            changed.resize(place + 1, b' ');
        }
        changed[place] = byte;
        self.replace_at(&mut root, path, Value::Text(changed.into()));

        Ok(Held::Value(Value::Text([byte][..].into())))
    }

    fn write_member(&mut self, object: &Object, link: &Link, write: Write) -> Outcome<Held> {
        match (link, write) {
            (Link::Field(name), Write::Value(value)) => self.assign_property(object, name, value).map(Held::Value),
            (Link::Field(name), Write::Refer) => self.property_cell(object, name).map(Held::Cell),
            (Link::Field(name), Write::Bind(cell)) => self.bind_property(object, name, cell),
            (Link::Field(name), Write::Unset) => self.unset_property(object, name).map(|()| Held::Empty),
            (link, write) => {
                self.require_array_access(object)?;
                let index = if let Link::Index(index) = link { index.clone() } else { Value::Null };
                match write {
                    Write::Value(value) => {
                        self.call_method(object, "offsetset", vec![index, value.clone()])?;

                        Ok(Held::Value(value))
                    }
                    Write::Unset => self.call_method(object, "offsetunset", vec![index]).map(|_| Held::Empty),
                    Write::Refer => match self.open_offset(object, index)? {
                        Root::Cell(cell) => Ok(Held::Cell(cell)),
                        Root::Temporary(value) => Ok(Held::Cell(cell(value))),
                        Root::Field(..) | Root::Extra(..) => Ok(Held::Empty),
                    },
                    Write::Bind(_) => Err(self.unknown("ArrayAccess", "a reference in an element of an object")),
                }
            }
        }
    }

    fn open_member(&mut self, object: &Object, link: &Link, is_unset: bool, is_array: bool) -> Outcome<Root> {
        match link {
            Link::Field(name) => self.open_property(object, name, is_unset, is_array),
            Link::Index(index) => self.open_offset(object, index.clone()),
            Link::Append => self.open_offset(object, Value::Null),
        }
    }

    fn open_offset(&mut self, object: &Object, index: Value) -> Outcome<Root> {
        self.require_array_access(object)?;
        let Some(method) = object.class.method("offsetget").cloned() else { return Ok(Root::Temporary(Value::Null)) };

        Ok(match self.invoke_method(object, &method, vec![index].into())? {
            Held::Cell(cell) => Root::Cell(cell),
            held => {
                let value = held.into_value();
                if !matches!(value, Value::Object(_)) {
                    self.note(format!("Indirect modification of overloaded element of {} has no effect", title(&object.class.name)))?;
                }

                Root::Temporary(value)
            }
        })
    }
}

fn read_at(root: &mut Root, links: &[Link], probe: impl FnOnce(&mut Value)) {
    root.change(|value| {
        let mut current = value;
        for link in links {
            let (Value::Array(array), Link::Index(index)) = (current, link) else { return };
            let Some(key) = simple_key(index) else { return };
            let Some(Slot::Value(next)) = Rc::make_mut(array).items.get_mut(&key) else { return };
            current = next;
        }
        probe(current);
    });
}
