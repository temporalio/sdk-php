use super::dereference::{cells, has_cells};
use super::guard::Guard;
use super::heap::{OUTSIDE, Object};
use super::index::Edit;
use super::language::{Destructor, Language};
use super::look::has_text;
use super::machine::Machine;
use super::writes::Writes;
use crate::effect::Effect;
use crate::graph::{Base, Constant, FunctionId, Key, Link, Name, Nothing, Operand, Place, Site};
use crate::value::{Atom, Content, Kinds, Value};

const GLOBALS: FunctionId = FunctionId(u32::MAX);
const DEPTH: usize = 4;

pub(super) enum Change {
    Assign(Value),
    Replace(Value),
    Remove,
    Refer,
    Lend,
}

pub(super) fn global(name: &Name) -> Site {
    let number = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
    let [first, second, third, fourth, rest @ ..] = number.to_be_bytes();

    Site { function: GLOBALS, block: u32::from_be_bytes([first, second, third, fourth]), step: u32::from_be_bytes(rest), part: 0 }
}

pub(super) fn has_globals(pointer: &Content) -> bool {
    pointer.atoms().iter().filter_map(Atom::place).any(|site| site.function == GLOBALS && site != OUTSIDE)
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn global(&mut self, name: &Name) -> Value {
        let site = global(name);
        let language = self.values.language;
        let is_escaped = !self.values.limits.left_out.is_empty();
        let start = || Object { fields: [(Key::Content, Value::new(language.global(name)))].into(), is_created: true, is_escaped, ..Object::default() };
        self.values.heap.objects.entry(site).or_insert_with(start);
        let name = self.values.names.visit(site, 0);

        self.settle(Value { name: Some(name), ..Value::new(Content::atom(Atom::Cell(site))) })
    }

    pub(super) fn base(&mut self, base: &Base<Nothing>) -> Value {
        match base {
            Base::Slot(slot) => self.slot(*slot),
            Base::Global(name) => self.global(name),
            Base::Value(value) => self.read(value),
            Base::Late(late) => match *late {},
        }
    }

    pub(super) fn change(&mut self, place: &Place<Nothing>, change: &Change) -> Option<Value> {
        let raw = self.base(&place.base);
        let is_removed = matches!(change, Change::Assign(_) | Change::Replace(_) | Change::Remove);
        let removed = is_removed.then(|| self.peek(place));
        let mut result = None;
        let new = match (self.own_global(place, &raw), change) {
            (true, Change::Replace(value)) => self.replace_global(raw, value.clone()),
            (true, Change::Remove) => {
                let absent = self.settle(Value::new(Content::any_or_absent()));

                self.replace_global(raw, absent)
            }
            _ => self.update(raw, &place.links, change, &mut result),
        };
        if let (Base::Global(name), [], Change::Refer | Change::Replace(_)) = (&place.base, &place.links[..], change) {
            let guard = Guard::Global(name.clone());
            if !self.keeps(&guard, &Content::any()) {
                let cells = result.clone().unwrap_or_else(|| self.raw_field(&new, Some(&Key::Content)));
                self.guard(&cells, vec![guard], &mut None);
            }
        }
        match &place.base {
            Base::Slot(slot) => self.state.slots[*slot] = new,
            Base::Value(Operand::Register(register)) if !place.links.is_empty() || matches!(change, Change::Remove) => {
                self.state.registers.insert(*register, new);
            }
            Base::Global(_) | Base::Value(_) => {}
            Base::Late(late) => match *late {},
        }
        self.destroy(removed.into_iter().collect());

        result
    }

    pub(super) fn destroy(&mut self, mut pending: Vec<Value>) {
        let (mut unknown, mut is_called) = (vec![], false);
        while let Some(value) = pending.pop() {
            pending.extend(value.content.array().into_iter().flat_map(|shape| shape.values().cloned()));
            let own = value.content.atoms().iter().filter_map(|atom| if let Atom::Object(_, class) = atom { Some(class) } else { None });
            match own.chain(value.content.classes()).map(|class| self.values.language.destructor(class)).max() {
                Some(Destructor::Unknown) => unknown.push(value),
                Some(Destructor::Called) => is_called = true,
                Some(Destructor::Absent) | None => {}
            }
        }
        if !unknown.is_empty() {
            self.apply(&Effect::unknown(Content::any()), unknown);
        } else if is_called {
            self.write(&Writes { reaches_outside: true, ..Writes::default() });
        }
    }

    fn own_global(&self, place: &Place<Nothing>, raw: &Value) -> bool {
        let own = match &place.base {
            Base::Global(name) => Some(global(name)),
            Base::Slot(slot) => self.values.language.global_slot(self.site.function, *slot).map(|name| global(&name)),
            Base::Value(_) | Base::Late(_) => None,
        };

        place.links.is_empty() && own.is_some_and(|own| raw.content.atoms().iter().filter_map(Atom::place).any(|site| site == own))
    }

    fn update(&mut self, raw: Value, links: &[Link], change: &Change, result: &mut Option<Value>) -> Value {
        let Some((link, rest)) = links.split_first() else { return self.change_here(raw, change, result) };
        if has_cells(&raw) {
            let container = self.dereference(raw.clone());
            let writes = self.foreign_writes;
            let new = self.update_direct(container.clone(), link, rest, change, result);
            let new = self.written(&container, new, writes, |machine| machine.dereference(raw.clone()));

            return match new {
                Some(new) => self.assign(raw, new, &mut None),
                None => raw,
            };
        }

        self.update_direct(raw, link, rest, change, result)
    }

    fn entered(&mut self, raw: Value, rest: &[Link], change: &Change) -> Value {
        if rest.is_empty() || matches!(change, Change::Remove) { raw } else { self.filled(raw) }
    }

    fn filled(&mut self, raw: Value) -> Value {
        if !raw.content.has(&Constant::Absent) {
            return raw;
        }
        let mut filled = Value { content: raw.content.without(&Constant::Absent), ..raw.unnamed() };
        filled.join(&Value::constant(Constant::Null), &mut vec![]);

        self.settle(filled)
    }

    fn update_direct(&mut self, container: Value, link: &Link, rest: &[Link], change: &Change, result: &mut Option<Value>) -> Value {
        self.check_container(&container.content, link);
        if let Link::Field(key) = link {
            let key = self.key(key);
            let old = self.raw_field(&container, key.as_ref());
            let old = self.entered(old, rest, change);
            let writes = self.foreign_writes;
            let new = self.update(old.clone(), rest, change, result);
            let new = self.written(&old, new, writes, |machine| machine.raw_field(&container, key.as_ref()));
            if let Some(new) = new {
                self.store_field(&container, key.as_ref(), &new);
                if rest.is_empty() && matches!(change, Change::Refer | Change::Replace(_)) {
                    let guards = self.field_guards(&container.content, key.as_ref());
                    self.guard(&new, guards, &mut None);
                }
            }
            self.foreign_writes += 1;

            return container;
        }
        self.run_accessor(&container);
        let (key, old) = match link {
            Link::Index(key) => {
                let key = self.index_key(&container.content, key);

                (Some(key.clone()), self.raw_index(&container, key.as_ref()))
            }
            _ => (None, self.settle(Value::constant(Constant::Absent))),
        };
        let old = self.entered(old, rest, change);
        let new = self.update(old, rest, change, result);
        if let Change::Assign(value) = change
            && rest.is_empty()
            && has_text(&container.content)
        {
            let mut stored = value.clone().unnamed();
            stored.content.join(&Content::any_of(Kinds::TEXT), &mut vec![]);
            if !matches!(key, Some(Some(Key::Int(0..)))) {
                stored.content.join(&Content::constant(Constant::Null), &mut vec![]);
            }
            *result = Some(self.settle(stored));
        }
        let edit = match change {
            Change::Remove if rest.is_empty() => Edit::Remove,
            Change::Remove => Edit::Replace,
            Change::Assign(_) | Change::Replace(_) | Change::Refer | Change::Lend => Edit::Add,
        };
        let new = self.with_item(&container, key.as_ref().map(Option::as_ref), new, edit);

        if matches!(change, Change::Lend) { self.either(container, &new) } else { new }
    }

    fn written(&mut self, old: &Value, new: Value, writes: u32, current: impl Fn(&mut Self) -> Value) -> Option<Value> {
        if self.foreign_writes == writes {
            return Some(new);
        }
        if new.content == old.content && old.content.is_pointer() {
            return None;
        }
        let current = current(self);
        let mut new = new.unnamed();
        self.join(&mut new, &current);

        Some(new)
    }

    fn change_here(&mut self, raw: Value, change: &Change, result: &mut Option<Value>) -> Value {
        match change {
            Change::Assign(value) => self.assign(raw, value.clone(), result),
            Change::Replace(value) => value.clone(),
            Change::Remove => self.settle(Value::constant(Constant::Absent)),
            Change::Lend => self.lent(raw),
            Change::Refer => {
                let (mut cells, mut direct) = cells(&raw);
                if !direct.content.is_nothing() {
                    let is_new = cells.content.is_nothing();
                    direct = self.filled(direct);
                    let cell = self.new_cell(&direct);
                    self.join(&mut cells, &cell.clone().unnamed());
                    cells = if is_new { cell } else { self.settle(cells.unnamed()) };
                }
                *result = Some(cells.clone());

                cells
            }
        }
    }

    fn replace_global(&mut self, raw: Value, value: Value) -> Value {
        let (own, mut other) = value.content.split(|atom| raw.content.atoms().contains(atom));
        if own.is_nothing() {
            self.store_field(&raw, Some(&Key::Content), &value);
        } else if !other.is_nothing() {
            let old = self.raw_field(&raw, Some(&Key::Content));
            other.join(&old.content, &mut self.values.lost);
            self.store_field(&raw, Some(&Key::Content), &Value { content: other, ..value.unnamed() });
        }

        raw
    }

    pub(super) fn assign(&mut self, raw: Value, value: Value, result: &mut Option<Value>) -> Value {
        self.assign_within(raw, value, DEPTH, result)
    }

    fn assign_within(&mut self, raw: Value, value: Value, depth: usize, result: &mut Option<Value>) -> Value {
        if !has_cells(&raw) {
            return value;
        }
        if depth == 0 {
            self.lend(&value);
            self.apply(&Effect::unknown(Content::any()), vec![raw.clone()]);

            return raw;
        }
        let (pointer, direct) = cells(&raw);
        let value = self.guarded(&pointer, value, result);
        let content = self.raw_field(&pointer, Some(&Key::Content));
        let content = self.assign_within(content, value.clone(), depth - 1, result);
        self.store_field(&pointer, Some(&Key::Content), &content);
        self.foreign_writes += 1;
        if direct.content.is_nothing() {
            return raw;
        }
        let mut mixed = raw.unnamed();
        self.join(&mut mixed, &value.unnamed());

        self.settle(mixed)
    }
}
