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
}

impl Block {
    pub fn new(name: String) -> Self {
        Self { name, steps: vec![], state: "s".into(), exit: vec![], targets: vec![] }
    }

    pub fn is_jump(&self) -> bool {
        self.steps.is_empty() && self.targets.len() == 1 && self.exit[0].1 == tla::string("jump")
    }

    pub fn render(&self) -> String {
        let exit = tla::record(&self.exit);
        if self.steps.is_empty() {
            return format!("{}(s, c) == {exit}", self.name);
        }

        format!("{}(s, c) ==\n    LET {}\n    IN {exit}", self.name, self.steps.join("\n        "))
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
    pub slots: RefCell<HashMap<String, String>>,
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
    pub depth: usize,
    pub base: &'static str,
}

impl Place {
    pub fn new(slot: String) -> Self {
        Self { slot, depth: 0, base: "c" }
    }

    pub fn read(&self, state: &str) -> String {
        format!("{state}.scopes[{}].vars.{}", self.scope(state), tla::identifier(&self.slot))
    }

    pub fn write(&self, state: &str, value: &str) -> String {
        format!("[{state} EXCEPT !.scopes[{}].vars.{} = {value}]", self.scope(state), tla::identifier(&self.slot))
    }

    fn scope(&self, state: &str) -> String {
        (0..self.depth).fold(self.base.to_string(), |scope, _| format!("{state}.scopes[{scope}].up"))
    }
}
