use super::{Argument, Case, Choice, Loop, Name, Reads, Value};
use crate::graph::Reason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub line: u32,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Call(Call),
    Yield(Yield),
    Write(Write),
    Choice(Choice),
    Switch(Vec<Case>),
    Loop(Loop),
    Try(Try),
    Return { value: Value, reads: Reads },
    Throw(Throw),
    Break(u32),
    Continue(u32),
    Label(String),
    Jump(String),
    NotKnown(Reason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub site: u32,
    pub object: Option<Value>,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Yield {
    pub number: u32,
    pub value: Value,
    pub is_from: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    pub name: Name,
    pub value: Value,
    pub adds: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Try {
    pub body: Vec<Step>,
    pub catches: Vec<Catch>,
    pub last: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catch {
    pub line: u32,
    pub classes: Vec<String>,
    pub name: Option<Name>,
    pub body: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Throw {
    New(Vec<String>),
    Caught(u32),
    NotKnown,
}
