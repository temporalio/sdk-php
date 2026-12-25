use crate::ast::{Function, Statement};
use crate::tla;
use crate::types::Environment;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Block {
    pub name: String,
    pub steps: Vec<String>,
    pub state: String,
    pub exit: Vec<(&'static str, String)>,
    pub targets: Vec<String>,
    pub forgets: Option<String>,
}

impl Block {
    pub fn new(name: String) -> Self {
        Self { name, steps: vec![], state: "s".into(), exit: vec![], targets: vec![], forgets: None }
    }

    pub fn is_jump(&self) -> bool {
        self.steps.is_empty() && self.forgets.is_none() && self.targets.len() == 1 && self.exit[0].1 == tla::string("jump")
    }

    pub fn append(&mut self, expression: &str) {
        self.state = format!("s{}", self.steps.len() + 1);
        self.steps.push(format!("{} == {expression}", self.state));
        self.exit[1].1 = self.state.clone();
    }

    pub fn render(&self) -> String {
        let exit = tla::record(&self.exit);
        let forgets = self.forgets.as_ref().map(|names| format!("s == Forget(s0, {names})"));
        let state = if forgets.is_some() { "s0" } else { "s" };
        let steps: Vec<&str> = forgets.as_deref().into_iter().chain(self.steps.iter().map(String::as_str)).collect();
        if steps.is_empty() {
            return format!("{}(s, c) == {exit}", self.name);
        }

        format!("{}({state}, c) ==\n    LET {}\n    IN {exit}", self.name, steps.join("\n        "))
    }
}

pub struct Routine {
    pub entry: String,
    slots: Vec<(String, Option<String>)>,
    taken: HashSet<String>,
    next: HashMap<String, usize>,
}

impl Routine {
    pub fn new(entry: String) -> Self {
        Self { entry, slots: vec![], taken: HashSet::new(), next: HashMap::new() }
    }

    pub fn slot(&mut self, name: &str, parameter: Option<String>) -> String {
        let mut slot = name.to_string();
        let number = self.next.entry(slot.clone()).or_insert(2);
        while self.taken.contains(&slot) {
            slot = format!("{name}_{number}");
            *number += 1;
        }
        self.taken.insert(slot.clone());
        self.slots.push((slot.clone(), parameter));

        slot
    }

    pub fn render(&self) -> String {
        let parameters: Vec<_> = std::iter::once("up").chain(self.slots.iter().filter_map(|(_, parameter)| parameter.as_deref())).collect();
        let variables: Vec<_> = self.slots.iter().map(|(slot, parameter)| (slot, parameter.clone().unwrap_or_else(|| "Null".into()))).collect();
        let record = tla::record(&[("pc", tla::string(&self.entry)), ("up", "up".into()), ("vars", tla::fields(&variables))]);

        format!("New_{}({}) == {record}", self.entry, parameters.join(", "))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Link {
    None,
    Call,
    Inline,
    Creator,
    Condition,
}

#[derive(Clone)]
pub enum Control {
    Loop { exit: String, next: String },
    Finally { body: Rc<Vec<Statement>>, catch: String },
}

#[derive(Clone)]
pub struct Frame {
    pub environment: Rc<Environment>,
    pub routine: usize,
    pub link: Link,
    pub parent: Option<Rc<Frame>>,
    pub exports: bool,
    pub returns: Option<(String, Place)>,
    pub slots: RefCell<HashMap<String, Place>>,
    pub bindings: RefCell<HashMap<String, String>>,
    pub controls: RefCell<Vec<Control>>,
}

impl Frame {
    pub fn new(environment: Rc<Environment>, routine: usize, link: Link, parent: Option<Rc<Self>>) -> Self {
        Self {
            environment,
            routine,
            link,
            parent,
            exports: false,
            returns: None,
            slots: RefCell::default(),
            bindings: RefCell::default(),
            controls: RefCell::default(),
        }
    }

    pub fn runs(&self, function: &Rc<Function>) -> bool {
        Rc::ptr_eq(&self.environment.function, function) || self.link == Link::Call && self.parent.as_ref().is_some_and(|parent| parent.runs(function))
    }

    pub fn has_finally(&self) -> bool {
        self.controls.borrow().iter().any(|control| matches!(control, Control::Finally { .. }))
    }
}

#[derive(Clone)]
pub struct Place {
    pub slot: String,
    pub is_cell: bool,
}

impl Place {
    pub fn new(slot: String) -> Self {
        Self { slot, is_cell: false }
    }

    pub fn is_own(&self) -> bool {
        !self.is_cell
    }

    pub fn read(&self, state: &str) -> String {
        match self.is_cell {
            true => cell(state, &self.held(state)),
            false => self.held(state),
        }
    }

    pub fn write(&self, state: &str, value: &str) -> String {
        match self.is_cell {
            true => format!("[{state} EXCEPT !.heap[{}.object].value = {value}]", self.held(state)),
            false => format!("[{state} EXCEPT !.scopes[c].vars.{} = {value}]", tla::identifier(&self.slot)),
        }
    }

    pub fn held(&self, state: &str) -> String {
        format!("{state}.scopes[c].vars.{}", tla::identifier(&self.slot))
    }
}

pub fn cell(state: &str, id: &str) -> String {
    format!("{state}.heap[{id}.object].value")
}
