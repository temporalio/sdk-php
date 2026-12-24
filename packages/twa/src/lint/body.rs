use super::arguments::Supplied;
use super::unbound_handler;
use crate::ast::Expr;
use mago_syntax::cst;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) line: u32,
    pub(super) column: u32,
    pub(super) start: u32,
    pub(super) end: u32,
}

#[derive(Clone)]
pub(super) struct Hit {
    pub(super) construct: String,
    pub(super) reason: &'static str,
    pub(super) place: Place,
}

#[derive(Clone)]
pub(super) enum Receiver {
    This,
    Self_,
    Static,
    Parent,
    Class(String),
    Property(String),
}

#[derive(Clone)]
pub(super) enum MethodName {
    Known(String),
    Late(Expr),
}

#[derive(Clone)]
pub(super) enum Condition {
    Cases(Vec<String>, bool),
    ReturnedClosure,
}

#[derive(Clone)]
pub(super) enum Call {
    Effect,
    Return(Vec<Call>, Option<Hit>),
    Replayed(Vec<Call>, Hit),
    Guard { test: Vec<Call>, branches: Vec<Call>, hit: Hit },
    Branch { condition: Condition, hits: Vec<Hit>, calls: Vec<Call> },
    Function { given: Supplied, name: String, fallback: Option<String>, callbacks: Vec<Call>, writes: Vec<Hit>, reason: Option<&'static str>, place: Place },
    External { class: String, hit: Hit },
    Promise { stub: Option<String>, hit: Hit },
    Handler(unbound_handler::Callback),
    Method { given: Supplied, receiver: Receiver, name: MethodName },
}

#[derive(Clone)]
pub(super) struct DefaultValue {
    pub(super) index: usize,
    pub(super) name: String,
    pub(super) hits: Vec<Hit>,
    pub(super) calls: Vec<Call>,
}

#[derive(Clone)]
pub(super) struct Body {
    pub(super) defaults: Vec<DefaultValue>,
    pub(super) owner: Option<String>,
    pub(super) method: String,
    pub(super) name: String,
    pub(super) file: String,
    pub(super) attributes: Vec<String>,
    pub(super) is_abstract: bool,
    pub(super) is_private: bool,
    pub(super) hits: Vec<Hit>,
    pub(super) calls: Vec<Call>,
}

pub(super) struct Unit {
    pub(super) name: String,
    pub(super) parent: Option<String>,
    pub(super) traits: Vec<String>,
    pub(super) adaptations: HashMap<String, (Option<String>, String)>,
    pub(super) interfaces: Vec<String>,
    pub(super) methods: Vec<Rc<Body>>,
    pub(super) concrete: HashMap<String, Rc<Body>>,
    pub(super) properties: HashMap<String, Option<String>>,
    pub(super) stubs: HashMap<String, bool>,
}

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) units: Vec<Unit>,
    pub(super) functions: Vec<Body>,
}

pub(super) enum Callback<'arena> {
    Bound(Vec<Hit>, Vec<Call>),
    ByReference(&'arena cst::Expression<'arena>),
}

#[derive(Default)]
pub(super) struct Found<'arena> {
    pub(super) stubs: HashMap<String, bool>,
    pub(super) promises: Vec<(String, Call)>,
    pub(super) result: Option<u32>,
    pub(super) values: HashMap<String, &'arena cst::Expression<'arena>>,
    pub(super) callbacks: HashMap<String, Callback<'arena>>,
    pub(super) stored: Vec<(String, Found<'arena>)>,
    pub(super) references: HashMap<String, String>,
    pub(super) hits: Vec<Hit>,
    pub(super) calls: Vec<Call>,
}
