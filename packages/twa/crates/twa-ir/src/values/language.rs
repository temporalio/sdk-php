use super::guard::Guard;
use super::hidden::HiddenCall;
use crate::effect::Effect;
use crate::graph::{Constant, FunctionId, Instruction, Key, LateForm, Name, Nothing, Operand, Place, Register, Routine, Row, Slot, Step};
use crate::value::{Classes, Content, Value};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Destructor {
    Absent,
    Called,
    Unknown,
}

pub trait Language: Classes {
    type Late: LateForm;

    fn routine(&self, function: FunctionId) -> Rc<Routine<Self::Late>>;

    fn resolve(&self, step: &Step<Self::Late>, facts: &Facts<'_>, free: Register) -> Resolution;

    fn effect(&self, row: &Row, operands: &[Content]) -> Effect {
        let _ = (row, operands);

        Effect::unknown(Content::any())
    }

    fn called(&self, row: &Row, operands: &[Content]) -> Vec<usize> {
        let _ = (row, operands);

        vec![]
    }

    fn hidden(&self, row: &Row, operands: &[Content]) -> Vec<HiddenCall> {
        let _ = (row, operands);

        vec![]
    }

    fn gives_suspended(&self, row: &Row) -> bool {
        let _ = row;

        false
    }

    fn is_apart(&self, row: &Row) -> bool {
        let _ = row;

        false
    }

    fn instances(&self, row: &Row, operands: &[Content]) -> Vec<Name> {
        let _ = (row, operands);

        vec![]
    }

    fn parameter(&self, function: FunctionId, position: usize) -> Content {
        let _ = (function, position);

        Content::any()
    }

    fn key(&self, constant: &Constant) -> Option<Key> {
        match constant {
            Constant::Int(number) => Some(Key::Int(*number)),
            Constant::Text(text) => Some(Key::Text(text.clone())),
            Constant::Absent | Constant::Null | Constant::Bool(_) | Constant::Float(_) => None,
        }
    }

    fn field(&self, class: &str, field: &Key) -> Content {
        let _ = (class, field);

        Content::any_or_absent()
    }

    fn absent_field(&self, class: &str) -> Content {
        let _ = class;

        Content::constant(Constant::Absent)
    }

    fn admitted(&self, class: &str, field: &Key, value: &Content) -> Content {
        let _ = (class, field);

        value.clone()
    }

    fn is_typed(&self, class: &str, field: &Key) -> bool {
        let _ = (class, field);

        false
    }

    fn is_typed_global(&self, name: &Name) -> bool {
        let _ = name;

        false
    }

    fn keeps(&self, guard: &Guard, value: &Content) -> bool {
        let _ = (guard, value);

        true
    }

    fn is_filled(&self, class: &str, field: &Key) -> bool {
        let _ = (class, field);

        false
    }

    fn global(&self, name: &Name) -> Content {
        let _ = name;

        Content::any()
    }

    fn methods(&self, class: &str) -> Vec<FunctionId> {
        let _ = class;

        vec![]
    }

    fn named(&self, value: &Content) -> Vec<FunctionId> {
        let _ = value;

        vec![]
    }

    fn global_slot(&self, function: FunctionId, slot: Slot) -> Option<Name> {
        let _ = (function, slot);

        None
    }

    fn error_handler(&self) -> Option<Name> {
        None
    }

    fn warns(&self, instruction: &Instruction<Nothing>, facts: &Facts<'_>) -> bool {
        let _ = (instruction, facts);

        true
    }

    fn is_single(&self, class: &str) -> bool {
        let _ = class;

        false
    }

    fn destructor(&self, class: &str) -> Destructor {
        let _ = class;

        Destructor::Absent
    }

    fn is_stub(&self, class: &str) -> bool {
        let _ = class;

        false
    }
}

#[derive(Clone, Debug)]
pub enum Resolution {
    NoFacts,
    Steps(Vec<Step<Nothing>>),
}

pub struct Facts<'a> {
    pub(super) function: FunctionId,
    pub(super) class: Option<&'a Name>,
    pub(super) read: &'a dyn Fn(&Operand) -> Value,
    pub(super) field: &'a dyn Fn(&Operand, &Key) -> Value,
    pub(super) place: &'a dyn Fn(&Place<Nothing>) -> Value,
}

impl Facts<'_> {
    pub fn value(&self, operand: &Operand) -> Value {
        (self.read)(operand)
    }

    pub fn field(&self, operand: &Operand, key: &Key) -> Value {
        (self.field)(operand, key)
    }

    pub fn place(&self, place: &Place<Nothing>) -> Value {
        (self.place)(place)
    }

    pub fn function(&self) -> FunctionId {
        self.function
    }

    pub fn class(&self) -> Option<&Name> {
        self.class
    }
}
