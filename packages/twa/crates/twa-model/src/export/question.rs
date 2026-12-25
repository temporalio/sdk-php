use super::own;
use super::writes::{Others, Written};
use crate::table::Table;
use std::collections::BTreeSet;
use twa_ir::engine::Live;
use twa_ir::graph::{Base, Block, End, Instruction, Link, Meaning, Nothing, Operand, Place, Register, Slot, Step};

#[derive(Default)]
pub(super) struct Question {
    pub text: String,
    pub is_opposite: bool,
    slots: BTreeSet<Slot>,
    registers: BTreeSet<Register>,
    fields: BTreeSet<String>,
}

pub(super) struct Reader<'a> {
    pub table: &'a dyn Table,
    pub cells: &'a Live,
    pub steps: &'a [Step<Nothing>],
}

impl Question {
    pub fn changes_by(&self, written: &Written, others: &Others) -> bool {
        match written {
            Written::Nothing => false,
            Written::Slot(slot) => self.slots.contains(slot),
            Written::Field(name) => self.fields.contains(name),
            Written::Heap => !self.fields.is_empty(),
            Written::All => true,
            Written::ByOthers => others.write(&self.fields),
        }
    }

    pub fn reads(&self, register: Option<Register>) -> bool {
        register.is_some_and(|register| self.registers.contains(&register))
    }

    pub fn changes_at(&self, block: &Block<Nothing>, others: &Others) -> bool {
        matches!(block.end, End::Suspend { .. }) && (self.changes_by(&Written::ByOthers, others) || self.reads(block.end.written()))
    }
}

impl Reader<'_> {
    pub fn question(&self, value: &Operand) -> Option<Question> {
        let mut question = Question::default();
        let mut value = value;
        while let Some((_, Instruction::Compute(row, operands))) = self.maker(value) {
            match row.meaning {
                Meaning::Not => question.is_opposite = !question.is_opposite,
                Meaning::Truth => {}
                _ => break,
            }
            value = &operands[0];
        }
        question.text = match self.maker(value) {
            Some((position, Instruction::Compute(row, operands))) if matches!(row.meaning, Meaning::NotSame | Meaning::NotEqual) => {
                question.is_opposite = !question.is_opposite;
                let name = if row.meaning == Meaning::NotSame { Meaning::Same } else { Meaning::Equal };

                self.compute(&format!("{name:?}"), operands, position, &mut question)?
            }
            _ => self.operand(value, &mut question)?,
        };

        Some(question)
    }

    fn maker(&self, value: &Operand) -> Option<(usize, &Instruction<Nothing>)> {
        let Operand::Register(register) = value else { return None };
        let position = self.steps.iter().rposition(|step| step.into == Some(*register))?;
        let is_same = self.steps[position + 1..].iter().all(|step| Written::by(step, self.table) == Written::Nothing);
        let is_pure = match &self.steps[position].instruction {
            Instruction::Load(..) => true,
            Instruction::Compute(row, _) => own::is_own(row) || self.table.text(row).is_some() && self.table.is_lasting(row),
            _ => false,
        };

        (is_same && is_pure).then(|| (position, &self.steps[position].instruction))
    }

    fn operand(&self, value: &Operand, question: &mut Question) -> Option<String> {
        match (self.maker(value), value) {
            (Some((position, Instruction::Compute(row, operands))), _) => {
                let name = match row.meaning {
                    Meaning::Other => row.name.to_string(),
                    meaning => format!("{meaning:?}"),
                };

                self.compute(&name, operands, position, question)
            }
            (Some((position, Instruction::Load(place, access))), _) => {
                let place = self.before(position).place(place, question)?;

                Some(format!("{} {place}", access.name))
            }
            (_, Operand::Register(register)) => {
                question.registers.insert(*register);

                Some(value.to_string())
            }
            (_, Operand::Slot(slot)) => {
                question.slots.insert(*slot);

                (!self.cells.is_cell(*slot)).then(|| value.to_string())
            }
            _ => Some(value.to_string()),
        }
    }

    fn compute(&self, name: &str, operands: &[Operand], position: usize, question: &mut Question) -> Option<String> {
        let reader = self.before(position);
        let operands: Option<Vec<_>> = operands.iter().map(|operand| reader.operand(operand, question)).collect();

        Some(format!("{name}({})", operands?.join(", ")))
    }

    fn place(&self, place: &Place<Nothing>, question: &mut Question) -> Option<String> {
        let mut text = match &place.base {
            Base::Slot(slot) => self.operand(&Operand::Slot(*slot), question)?,
            Base::Value(value) => self.operand(value, question)?,
            Base::Global(_) | Base::Late(_) => return None,
        };
        for link in &place.links {
            let (Link::Index(key) | Link::Field(key)) = link else { return None };
            let name = self.operand(key, question)?;
            text = if matches!(link, Link::Field(_)) { format!("{text}.{name}") } else { format!("{text}[{name}]") };
            if matches!(link, Link::Field(_)) {
                question.fields.insert(name);
            }
        }

        Some(text)
    }

    fn before(&self, position: usize) -> Self {
        Self { steps: &self.steps[..position], ..*self }
    }
}
