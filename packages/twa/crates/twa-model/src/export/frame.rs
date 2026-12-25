use super::body::Body;
use super::model::Model;
use super::names::{self, Variable};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Constant, Operand, Register, Slot};

pub(super) const OBJECT: &str = "[object |-> ";

#[derive(Clone)]
pub(super) struct Frame<'a> {
    pub model: &'a Model<'a>,
    pub body: &'a Body,
    pub state: String,
    pub names: Vec<(String, String)>,
    states: usize,
    used: BTreeSet<String>,
    assumed: BTreeSet<&'static str>,
    values: BTreeMap<Variable, String>,
}

impl<'a> Frame<'a> {
    pub fn new(model: &'a Model<'a>, body: &'a Body) -> Self {
        Self { model, body, state: "s".into(), names: vec![], states: 0, used: BTreeSet::new(), assumed: BTreeSet::new(), values: BTreeMap::new() }
    }

    pub fn update(&mut self, change: &str) {
        self.next(format!("[{} EXCEPT {change}]", self.state));
    }

    pub fn next(&mut self, state: String) {
        self.states += 1;
        let next = format!("s{}", self.states);
        self.names.push((next.clone(), state));
        self.state = next;
    }

    pub fn allocate(&mut self, fields: &str) -> String {
        self.update(&format!("!.heap = Append(@, {fields})"));

        format!("[object |-> Len({}.heap)]", self.state)
    }

    pub fn define(&mut self, register: Register, value: String) {
        let is_name = !value.contains(' ');
        let value = if is_name || self.body.uses(register) < 2 {
            value
        } else {
            let name = self.name(register);
            self.names.push((name.clone(), value));

            name
        };
        self.values.insert(Variable::Register(register), value);
    }

    pub fn name(&mut self, register: Register) -> String {
        let name = self.body.variable_name(Variable::Register(register));
        let mut names = std::iter::once(name.clone()).chain((2..).map(|number| format!("{name}_{number}")));
        let name = names.find(|name| !self.used.contains(name)).expect("a free name");
        self.used.insert(name.clone());

        name
    }

    pub fn assume(&mut self, kind: &'static str, assumption: &str) {
        if self.assumed.insert(kind) {
            self.next(format!("Assume({}, \"{kind}\", {})", self.state, names::text(assumption.as_bytes())));
        }
    }

    pub fn set(&mut self, variable: Variable, value: String) {
        self.values.insert(variable, value);
    }

    pub fn raw(&self, variable: Variable) -> String {
        match self.values.get(&variable) {
            Some(value) => value.clone(),
            None if self.body.variables.contains(&variable) => self.kept(variable),
            None => self.constant_slot(variable).unwrap_or_else(|| "Null".into()),
        }
    }

    fn constant_slot(&self, variable: Variable) -> Option<String> {
        let Variable::Slot(slot) = variable else { return None };

        self.body.constants.get(&slot).cloned()
    }

    pub fn slot(&self, slot: Slot) -> String {
        let value = self.raw(Variable::Slot(slot));

        if self.body.is_cell(slot) { format!("{}{}.value", self.state, heap(&value)) } else { value }
    }

    pub fn operand(&self, operand: &Operand) -> String {
        match operand {
            Operand::Register(register) => self.raw(Variable::Register(*register)),
            Operand::Slot(slot) => self.slot(*slot),
            Operand::Constant(constant) => self.constant(constant),
            Operand::Function(function) => self.model.closure(*function, &[]),
        }
    }

    pub fn changes(&self, live: &BTreeSet<Variable>) -> Vec<(String, String)> {
        let changed = live.intersection(&self.body.variables).filter_map(|&variable| {
            let value = self.values.get(&variable).filter(|value| **value != self.kept(variable))?;

            Some((self.body.variable_name(variable), value.clone()))
        });

        changed.collect()
    }

    fn kept(&self, variable: Variable) -> String {
        format!("v.{}", self.body.variable_name(variable))
    }

    fn constant(&self, constant: &Constant) -> String {
        match constant {
            Constant::Absent => self.model.forms.absent.into(),
            Constant::Null => "Null".into(),
            Constant::Bool(true) => "TRUE".into(),
            Constant::Bool(false) => "FALSE".into(),
            Constant::Int(number) if *number < 0 => format!("({number})"),
            Constant::Int(number) => number.to_string(),
            Constant::Float(_) => "Opaque".into(),
            Constant::Text(text) => names::text(text),
        }
    }
}

pub(super) fn heap(pointer: &str) -> String {
    match pointer.strip_prefix(OBJECT).and_then(|rest| rest.strip_suffix(']')) {
        Some(id) => format!(".heap[{id}]"),
        None => format!(".heap[{pointer}.object]"),
    }
}
