use super::frame::Frame;
use super::names::{self, Variable};
use super::own;
use super::raise::assumption;
use crate::checks::{COMMAND, ERROR};
use crate::sdk::{self, Form, Given};
use crate::table::fill;
use twa_ir::graph::{Base, Creation, Instruction, LIBRARY, Line, Meaning, Nothing, Operand, Reach, Row, Step};

impl Frame<'_> {
    pub fn step(&mut self, step: &Step<Nothing>) {
        let value = self.instruction(&step.instruction, step.line);
        if let Some(register) = step.into {
            self.define(register, value);
        }
    }

    fn instruction(&mut self, instruction: &Instruction<Nothing>, line: Line) -> String {
        match instruction {
            Instruction::Load(place, row) if row.meaning.is_copy() && place.links.is_empty() => self.load(place),
            Instruction::Load(place, row) => {
                let value = self.load(place);

                self.compute(row, &[value], line)
            }
            Instruction::Store(place, value) => {
                let value = self.operand(value);
                self.store(place, &value);

                value
            }
            Instruction::Refer(place) => self.cell(place),
            Instruction::Bind(place, cell) => {
                let cell = self.operand(cell);
                if let Base::Slot(slot) = &place.base {
                    self.set(Variable::Slot(*slot), cell.clone());
                }

                cell
            }
            Instruction::Unset(place) => {
                self.unset(place);

                self.model.forms.absent.into()
            }
            Instruction::Compute(row, operands) => {
                let operands = self.operands(operands);

                self.compute(row, &operands, line)
            }
            Instruction::New(creation) => self.create(creation),
            Instruction::Call(..) => self.unknown(&format!("the unknown call at {}", self.source(line)), true),
            Instruction::Unknown { kind, reach, .. } => {
                let can_send = **kind != *LIBRARY && !matches!(reach, Reach::Nothing);

                self.unknown(&format!("the unknown form {kind} at {}", self.source(line)), can_send)
            }
            Instruction::Late(late) => match *late {},
        }
    }

    pub fn operands(&self, operands: &[Operand]) -> Vec<String> {
        operands.iter().map(|operand| self.operand(operand)).collect()
    }

    pub fn source(&self, line: Line) -> &str {
        self.model.sources.text(line)
    }

    pub fn place(&self, line: Line) -> String {
        names::text(self.source(line).as_bytes())
    }

    fn compute(&mut self, row: &Row, operands: &[String], line: Line) -> String {
        if row.can_throw {
            self.assume(ERROR, &assumption(row, self.source(line)));
        }
        if &*row.name == own::ASSUME {
            self.next(format!("(IF {} = Opaque THEN Assume({}, \"{ERROR}\", {}) ELSE {})", operands[0], self.state, operands[1], self.state));
        }
        if row.meaning == Meaning::Claim {
            self.next(fill(own::TRUSTS, &self.state, &operands.iter().map(String::as_str).collect::<Vec<_>>()));
        }
        if let Some(change) = own::change(row) {
            self.next(fill(change, &self.state, &operands.iter().map(String::as_str).collect::<Vec<_>>()));
        }
        if let Some(Form::Value(value)) = sdk::method(&row.name).map(|method| method.form) {
            return value(&Given { state: &self.state, forms: &self.model.forms, operands, place: self.place(line) });
        }
        if &*row.name == own::LIST {
            return fill(self.model.forms.new_list, &self.state, &operands.iter().map(String::as_str).collect::<Vec<_>>());
        }
        match own::text(&row.name).or_else(|| self.model.table.text(row).map(|text| text.value)) {
            Some(text) => fill(text, &self.state, &operands.iter().map(String::as_str).collect::<Vec<_>>()),
            None => "Opaque".into(),
        }
    }

    fn unknown(&mut self, form: &str, can_send: bool) -> String {
        self.assume(ERROR, &format!("{form} raises no error"));
        if can_send {
            self.assume(COMMAND, &format!("{form} sends no command"));
        }

        "Opaque".into()
    }

    fn create(&mut self, creation: &Creation) -> String {
        match creation {
            Creation::Object { class, fields } => {
                let used = self.model.table.used_fields(class);
                let absent = used.iter().filter(|(used, _)| fields.iter().all(|(name, _)| name != used));
                let fields = fields.iter().map(|(name, value)| (&**name, self.operand(value)));
                let object = names::object(class, fields.chain(absent.map(|(name, value)| (&**name, (*value).into()))));

                if self.model.table.is_single(class) { object } else { self.allocate(&object) }
            }
            Creation::Closure { function, captures } => self.model.closure(*function, &self.operands(captures)),
            Creation::Method { owner, targets } => {
                let owner = self.operand(owner);
                let (last, others) = targets.split_last().expect("a method with a target");
                let last = self.model.closure(last.1, std::slice::from_ref(&owner));

                others.iter().rfold(last, |rest, (class, function)| {
                    let closure = self.model.closure(*function, std::slice::from_ref(&owner));
                    let test = fill(own::text(own::HAS_CLASS).expect("a text"), &self.state, &[&owner, &names::text(class.as_bytes())]);

                    format!("(IF {test} THEN {closure} ELSE {rest})")
                })
            }
        }
    }
}
