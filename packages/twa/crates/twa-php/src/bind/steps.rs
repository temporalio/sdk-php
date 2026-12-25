use super::text;
use crate::language::Operator;
use crate::rows::Relative;
use std::collections::HashMap;
use std::rc::Rc;
use twa_ir::graph::{Constant, Instruction, Key, Line, Name, Nothing, Operand, Reach, Register, Row, Step};
use twa_ir::value::{Atom, Content, Value};
use twa_ir::values::Facts;

pub struct Steps<'f> {
    pub facts: &'f Facts<'f>,
    pub line: Line,
    steps: Vec<Step<Nothing>>,
    first: Register,
    free: Register,
    learned: HashMap<Register, Content>,
}

impl<'f> Steps<'f> {
    pub fn new(facts: &'f Facts<'f>, free: Register, line: Line) -> Self {
        Self { facts, line, steps: vec![], first: free, free, learned: HashMap::new() }
    }

    pub fn value(&self, operand: &Operand) -> Value {
        match operand {
            Operand::Register(register) if self.learned.contains_key(register) => Value::new(self.learned[register].clone()),
            operand if self.is_new(operand) => Value::new(Content::any()),
            operand => self.facts.value(operand),
        }
    }

    pub fn learn(&mut self, operand: &Operand, content: Content) {
        if let Operand::Register(register) = operand {
            self.learned.insert(*register, content);
        }
    }

    fn is_new(&self, operand: &Operand) -> bool {
        matches!(operand, Operand::Register(register) if *register >= self.first)
    }

    pub fn content(&self, operand: &Operand) -> Content {
        self.value(operand).content
    }

    pub fn relative(&self, relative: Relative) -> Option<Name> {
        self.facts.class().filter(|_| relative == Relative::Late).cloned()
    }

    pub fn text(&self, operand: &Operand) -> Option<Name> {
        text(&self.content(operand))
    }

    pub fn field(&self, owner: &Operand, name: &str) -> Option<Constant> {
        if self.is_new(owner) {
            return None;
        }
        match self.facts.field(owner, &Key::Text(name.as_bytes().into())).content.single() {
            Some(Atom::Constant(constant)) => Some(constant.clone()),
            _ => None,
        }
    }

    pub fn known(&self, operand: &Operand) -> Operand {
        match self.content(operand).single() {
            Some(Atom::Constant(Constant::Absent)) if !matches!(operand, Operand::Constant(_)) => Operand::NULL,
            Some(Atom::Constant(constant)) => Operand::Constant(constant.clone()),
            _ => operand.clone(),
        }
    }

    pub fn emit(&mut self, instruction: Instruction<Nothing>) -> Operand {
        let into = self.free;
        self.free += 1;
        self.steps.push(Step { into: Some(into), instruction, line: self.line });

        Operand::Register(into)
    }

    pub fn run(&mut self, instruction: Instruction<Nothing>) {
        self.steps.push(Step { into: None, instruction, line: self.line });
    }

    pub fn compute(&mut self, row: Rc<Row>, operands: Vec<Operand>) -> Operand {
        self.emit(Instruction::Compute(row, operands))
    }

    pub fn operator(&mut self, operator: Operator, operands: Vec<Operand>) -> Operand {
        self.compute(operator.row(), operands)
    }

    pub fn unknown(&mut self, kind: &str, reason: impl AsRef<str>, reach: Reach<Nothing>) -> Operand {
        self.emit(Instruction::Unknown { kind: kind.into(), reason: reason.as_ref().into(), reach })
    }

    pub fn free(&self) -> Register {
        self.free
    }

    pub fn extend(&mut self, steps: Vec<Step<Nothing>>) {
        for step in steps {
            self.free = self.free.max(step.into.map_or(0, |into| into + 1));
            self.steps.push(step);
        }
    }

    pub fn into(mut self, into: Option<Register>, value: Operand) -> Vec<Step<Nothing>> {
        let is_last = self.steps.last().and_then(|step| step.into).map(Operand::Register) == Some(value.clone());
        match (self.steps.last_mut(), into) {
            (Some(last), Some(into)) if is_last => last.into = Some(into),
            (Some(_), None) => {}
            _ => {
                self.steps.push(Step { into, instruction: Instruction::Compute(Operator::Copy.row(), vec![value]), line: self.line });
            }
        }

        self.steps
    }
}
