use super::frame::{Frame, OBJECT, heap};
use super::names::{self, Variable};
use crate::table::fill;
use twa_ir::graph::{Base, Constant, Link, Nothing, Operand, Place};

const UNKNOWN: &str = "Opaque";

enum Target {
    Whole,
    Heap { owner: String, field: String },
}

impl Frame<'_> {
    pub fn load(&self, place: &Place<Nothing>) -> String {
        place.links.iter().fold(self.base(&place.base), |value, link| self.part(&value, link))
    }

    pub fn store(&mut self, place: &Place<Nothing>, value: &str) {
        let (target, links) = self.target(place);
        self.write(&place.base, target, links, |frame, container| frame.replaced(container, links, value));
    }

    pub fn unset(&mut self, place: &Place<Nothing>) {
        match (&place.base, place.links.as_slice()) {
            (Base::Slot(slot), []) if self.body.is_cell(*slot) => self.renew(*slot, "Null"),
            (Base::Slot(slot), []) => self.set(Variable::Slot(*slot), "Null".into()),
            _ => {
                let (target, links) = self.target(place);
                self.write(&place.base, target, links, |frame, container| frame.removed(container, links));
            }
        }
    }

    pub fn renew(&mut self, slot: usize, value: &str) {
        let cell = self.allocate(&format!("[value |-> {value}]"));
        self.set(Variable::Slot(slot), cell);
    }

    pub fn cell(&mut self, place: &Place<Nothing>) -> String {
        if let (Base::Slot(slot), []) = (&place.base, place.links.as_slice()) {
            return self.raw(Variable::Slot(*slot));
        }
        self.store(place, UNKNOWN);

        self.allocate(&format!("[value |-> {UNKNOWN}]"))
    }

    fn base(&self, base: &Base<Nothing>) -> String {
        match base {
            Base::Slot(slot) => self.slot(*slot),
            Base::Value(value) => self.operand(value),
            Base::Global(_) => "Opaque".into(),
            Base::Late(late) => match *late {},
        }
    }

    fn part(&self, value: &str, link: &Link) -> String {
        match link {
            Link::Index(key) => fill(self.model.forms.places.read_key, &self.state, &[value, &self.operand(key)]),
            Link::Field(name) if value.starts_with(OBJECT) => format!("{}{}{}", self.state, heap(value), self.field(name)),
            Link::Field(name) => format!("FieldOf({}, {value}, {})", self.state, self.operand(name)),
            Link::Append => "Opaque".into(),
        }
    }

    fn target<'p>(&self, place: &'p Place<Nothing>) -> (Target, &'p [Link]) {
        let position = place.links.iter().rposition(|link| matches!(link, Link::Field(_)));
        match (position, &place.base) {
            (Some(position), base) => {
                let owner = place.links[..position].iter().fold(self.base(base), |value, link| self.part(&value, link));
                let Link::Field(name) = &place.links[position] else { unreachable!("the position of a field") };

                (Target::Heap { field: self.field(name), owner }, &place.links[position + 1..])
            }
            (None, Base::Slot(slot)) if self.body.is_cell(*slot) => {
                (Target::Heap { owner: self.raw(Variable::Slot(*slot)), field: ".value".into() }, &place.links)
            }
            (None, _) => (Target::Whole, &place.links),
        }
    }

    fn field(&self, name: &Operand) -> String {
        match name {
            Operand::Constant(Constant::Text(text)) => std::str::from_utf8(text).map_or_else(|_| "[Opaque]".into(), names::field),
            _ => format!("[{}]", self.operand(name)),
        }
    }

    fn write(&mut self, base: &Base<Nothing>, target: Target, links: &[Link], changed: impl Fn(&Self, &str) -> String) {
        match (target, base) {
            (Target::Heap { owner, field }, _) => {
                let change = format!("!{}{field} = {}", heap(&owner), changed(self, "@"));
                if self.is_object(&owner) {
                    self.update(&change);
                } else {
                    self.next(format!("(IF Has({owner}, \"object\") THEN [{0} EXCEPT {change}] ELSE {0})", self.state));
                }
            }
            (Target::Whole, Base::Slot(slot)) => {
                let own = if links.is_empty() { String::new() } else { self.slot(*slot) };
                let value = changed(self, &own);
                self.set(Variable::Slot(*slot), value);
            }
            (Target::Whole, _) => {}
        }
    }

    fn is_object(&self, owner: &str) -> bool {
        let is_kept = |slot: usize| owner == self.raw(Variable::Slot(slot));

        owner.starts_with(OBJECT)
            || self.body.routine.receiver.is_some_and(is_kept)
            || (0..self.body.routine.slots.len()).any(|slot| self.body.is_cell(slot) && is_kept(slot))
    }

    fn replaced(&self, container: &str, links: &[Link], value: &str) -> String {
        let places = &self.model.forms.places;
        match links {
            [] => value.into(),
            [Link::Index(key), rest @ ..] => {
                let key = self.operand(key);
                let item = if rest.is_empty() { String::new() } else { fill(places.read_key, &self.state, &[container, &key]) };

                fill(places.write_key, &self.state, &[container, &key, &self.replaced(&item, rest, value)])
            }
            [Link::Append | Link::Field(_), rest @ ..] => fill(places.append, &self.state, &[container, &self.replaced("Null", rest, value)]),
        }
    }

    fn removed(&self, container: &str, links: &[Link]) -> String {
        let places = &self.model.forms.places;
        match links {
            [Link::Index(key)] => fill(places.remove_key, &self.state, &[container, &self.operand(key)]),
            [Link::Index(key), rest @ ..] => {
                let key = self.operand(key);
                let item = fill(places.read_key, &self.state, &[container, &key]);

                fill(places.write_key, &self.state, &[container, &key, &self.removed(&item, rest)])
            }
            _ => self.model.forms.absent.into(),
        }
    }
}
