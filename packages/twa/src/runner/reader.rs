use super::{Assertion, Read};
use crate::ast::{Class, Function, Kind, Statement};
use crate::project::Project;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::rc::Rc;

pub(super) struct Reader<'a> {
    pub(super) project: &'a Project,
    pub(super) class: &'a Class,
    pub(super) assertions: Vec<Assertion>,
    pub(super) properties: HashMap<String, Item>,
    pub(super) calls: Vec<String>,
}

pub(super) enum Op {
    Assert(usize),
    Return,
}

#[derive(Clone)]
pub(super) enum Item {
    Php(Value),
    World(Box<World>),
    Expression(Value),
    Activity(String, Option<Vec<Value>>),
    Message(String, Option<Vec<Value>>),
    Update(String, Option<Vec<Value>>),
    Closure(Rc<Function>, HashMap<String, Item>),
}

#[derive(Clone)]
pub(super) struct World {
    pub(super) class: String,
    pub(super) options: Map<String, Value>,
    pub(super) given: Map<String, Value>,
}

pub(super) struct Frame {
    pub(super) method: String,
    pub(super) helper: bool,
    pub(super) variables: HashMap<String, Item>,
}

pub(super) struct Unread {
    pub(super) line: u32,
    pub(super) message: String,
}

impl Reader<'_> {
    pub(super) fn test(&mut self, method: &Function) -> Read<Vec<Op>> {
        self.properties.clear();
        if !method.parameters.is_empty() {
            return Err(unread(method.at.line, "a test method with parameters"));
        }
        let mut ops = vec![];
        self.body(&method.body, &mut Frame { method: method.name.clone(), helper: false, variables: HashMap::new() }, &mut ops)?;

        Ok(ops)
    }

    pub(super) fn body(&mut self, statements: &[Statement], frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Option<Item>> {
        for statement in statements {
            let line = statement.at.line;
            match &statement.kind {
                Kind::Expression(expression) => {
                    self.expression(expression, frame, ops)?;
                }
                Kind::Return(Some(value)) => return Ok(Some(self.expression(value, frame, ops)?)),
                Kind::Return(None) => {
                    if !frame.helper {
                        ops.push(Op::Return);
                    }
                    return Ok(None);
                }
                Kind::Nothing | Kind::Label(_) => {}
                Kind::Goto(_) => return Err(unread(line, "a goto statement")),
                Kind::Try { .. } => return Err(unread(line, "a try statement")),
                Kind::If { .. } => return Err(unread(line, "an if statement")),
                Kind::For { .. } | Kind::DoWhile { .. } => return Err(unread(line, "a loop")),
                Kind::Foreach { .. } => return Err(unread(line, "a foreach statement")),
                Kind::Switch { .. } => return Err(unread(line, "a switch statement")),
                Kind::Break(_) | Kind::Continue(_) => return Err(unread(line, "a break or continue statement")),
                Kind::Unset(_) => return Err(unread(line, "unset")),
                Kind::Block(_) => return Err(unread(line, "a block")),
                Kind::Unsupported(name) => return Err(unread(line, *name)),
            }
        }

        Ok(None)
    }
}

pub(super) fn unread(line: u32, construct: impl Into<String>) -> Unread {
    Unread { line, message: format!("uses {}, which the runner does not read.", construct.into()) }
}
