use super::raised::APPLICATION_FAILURE;
use std::collections::BTreeMap;
use twa_ir::graph::{Base, Constant, Instruction, Link, Nothing, Operand, Place, Site, Step};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Observer, Spot, View};
use twa_php::language::Operator;

const COMPLETES_ELSEWHERE: &str = "Temporal\\Activity::doNotCompleteOnReturn";

pub enum Raise {
    Created(String, Content, Content),
    Unread(Content),
}

#[derive(Default)]
pub struct Observed {
    pub raises: BTreeMap<Site, Raise>,
    pub fields: BTreeMap<Site, (Content, Content)>,
    places: BTreeMap<Site, String>,
}

impl Observed {
    pub fn place(&self, site: Site) -> String {
        self.places.get(&site).cloned().unwrap_or_default()
    }

    pub fn completes_elsewhere(&self) -> Option<String> {
        self.places.values().find(|place| place.starts_with(COMPLETES_ELSEWHERE)).map(|place| format!("another process completes the activity after {place}"))
    }
}

impl Observer for Observed {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let content = |operand: &Operand| view.value(operand).content;
        let (raise, name) = match &step.instruction {
            Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::Throwable) => {
                let Some(Atom::Constant(Constant::Text(class))) = content(&operands[0]).single().cloned() else { return };

                (Raise::Created(String::from_utf8_lossy(&class).into(), Content::default(), Content::default()), row.name.to_string())
            }
            Instruction::Compute(row, operands) if row.name.strip_suffix("::__construct") == Some(APPLICATION_FAILURE) => {
                (Raise::Created(APPLICATION_FAILURE.into(), content(&operands[1]), content(&operands[2])), row.name.to_string())
            }
            Instruction::Compute(row, operands) => match view.effect(row, operands).throws.content() {
                Some(raised) => (Raise::Unread(raised), row.name.to_string()),
                None => return,
            },
            Instruction::Call(..) => (Raise::Unread(Content::any()), "a call".into()),
            Instruction::Unknown { reason, .. } => (Raise::Unread(Content::any()), reason.to_string()),
            Instruction::Store(place, value) => return self.store(place, &content(value), view),
            _ => return,
        };
        self.raises.insert(spot.site, raise);
        self.places.insert(spot.site, format!("{name} at line {}", spot.line));
    }
}

impl Observed {
    fn store(&mut self, place: &Place<Nothing>, value: &Content, view: &dyn View) {
        let [Link::Field(Operand::Constant(Constant::Text(name)))] = &place.links[..] else { return };
        let owner = match &place.base {
            Base::Slot(slot) => view.value(&Operand::Slot(*slot)),
            Base::Value(owner) => view.value(owner),
            _ => return,
        };
        for object in owner.content.atoms().iter().filter_map(Atom::place) {
            let (kind, is_final) = self.fields.entry(object).or_default();
            match &**name {
                b"type" => kind.join(value, &mut vec![]),
                b"nonRetryable" => is_final.join(value, &mut vec![]),
                _ => continue,
            };
        }
    }
}
