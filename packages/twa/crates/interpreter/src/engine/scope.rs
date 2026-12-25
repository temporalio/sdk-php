use super::frame::{Frame, Held};
use super::{Engine, Outcome};
use crate::value::{Cell, Name, Value, cell};
use twa_ir::graph::{Constant, Operand, Slot};

impl Frame {
    fn place_of(&self, slot: Slot) -> usize {
        self.places.as_ref().map_or(slot, |places| places[slot])
    }

    pub fn find(&self, slot: Slot) -> Option<Cell> {
        self.activation.variables.borrow().cells[self.place_of(slot)].clone()
    }

    pub fn require(&self, slot: Slot) -> Cell {
        let place = self.place_of(slot);

        self.activation.variables.borrow_mut().cells[place].get_or_insert_with(|| cell(Value::Null)).clone()
    }

    pub fn bind(&self, slot: Slot, value: Option<Cell>) -> Option<Cell> {
        let place = self.place_of(slot);

        std::mem::replace(&mut self.activation.variables.borrow_mut().cells[place], value)
    }

    pub fn find_named(&self, name: &str) -> Option<Cell> {
        self.activation.variables.borrow().cells.get(name).cloned().flatten()
    }

    pub fn require_named(&self, name: &Name) -> Cell {
        let mut variables = self.activation.variables.borrow_mut();

        variables.cells.entry(name.clone()).or_default().get_or_insert_with(|| cell(Value::Null)).clone()
    }

    pub fn bind_named(&self, name: &Name, value: Option<Cell>) -> Option<Cell> {
        self.activation.variables.borrow_mut().cells.insert(name.clone(), value).flatten()
    }
}

impl Engine<'_> {
    pub fn slot(&mut self, frame: &Frame, slot: Slot) -> Outcome<Value> {
        match frame.find(slot) {
            Some(cell) => Ok(cell.borrow().clone()),
            None => self.undefined(&frame.routine.slots[slot].clone()),
        }
    }

    pub fn undefined(&mut self, name: &str) -> Outcome<Value> {
        if name == "this" {
            return Err(self.error("Using $this when not in object context"));
        }
        self.warn(format!("Undefined variable ${name}"))?;

        Ok(Value::Null)
    }

    pub fn operand(&mut self, frame: &Frame, operand: &Operand) -> Outcome<Value> {
        match operand {
            Operand::Register(register) => Ok(frame.registers[*register].value()),
            Operand::Slot(slot) => self.slot(frame, *slot),
            Operand::Constant(constant) => Ok(constant.into()),
            Operand::Function(function) => self.function_value(*function),
        }
    }

    pub fn held(&mut self, frame: &Frame, operand: &Operand) -> Outcome<Held> {
        match operand {
            Operand::Register(register) => Ok(frame.registers[*register].clone()),
            Operand::Constant(Constant::Absent) => Ok(Held::Empty),
            operand => self.operand(frame, operand).map(Held::Value),
        }
    }
}

impl From<&Constant> for Value {
    fn from(constant: &Constant) -> Self {
        match constant {
            Constant::Absent | Constant::Null => Self::Null,
            Constant::Bool(value) => Self::Bool(*value),
            Constant::Int(value) => Self::Int(*value),
            Constant::Float(value) => Self::Float(value.0),
            Constant::Text(value) => Self::Text(value.clone()),
        }
    }
}
