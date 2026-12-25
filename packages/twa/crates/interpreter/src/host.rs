use crate::value::{Bytes, Key, Name, Object, Slot, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Class,
    Interface,
    Trait,
    Enum,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Visibility {
    Public,
    Protected,
    Private(Name),
}

#[derive(Clone, Debug)]
pub enum Content {
    Slot(Slot),
    Uninitialized(String),
    Virtual,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: Key,
    pub visibility: Visibility,
    pub content: Content,
}

#[derive(Clone, Debug)]
pub struct View {
    pub class: Name,
    pub handle: usize,
    pub case: Option<Name>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug)]
pub struct Class {
    pub name: Name,
    pub kind: Kind,
    pub parent: Option<Name>,
    pub place: Option<(Name, u32)>,
}

#[derive(Clone, Debug)]
pub struct Method {
    pub name: Name,
    pub class: Name,
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_abstract: bool,
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub function: Option<Name>,
    pub class: Option<Name>,
    pub late_class: Option<Name>,
    pub object: Option<Value>,
    pub is_static: bool,
    pub arguments: Vec<(Option<Name>, Value)>,
    pub file: Option<Name>,
    pub line: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Warning,
    Notice,
    Deprecated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handler {
    Error,
    Exception,
}

#[derive(Clone, Debug)]
pub enum Stop {
    Thrown(Value),
    Unknown(String),
    Exit,
    Fatal,
}

pub trait Machine {
    fn print(&mut self, text: &[u8]) -> Result<(), Stop>;
    fn notice(&mut self, level: Level, message: &str) -> Result<(), Stop>;
    fn raise(&mut self, class: &str, message: &str) -> Stop;
    fn call(&mut self, callee: &Value, arguments: Vec<(Option<Name>, Slot)>) -> Result<Value, Stop>;
    fn text(&mut self, value: &Value) -> Result<Bytes, Stop>;
    fn is_callable(&mut self, value: &Value) -> Result<bool, Stop>;
    fn compare(&mut self, left: &Value, right: &Value, is_identical: bool) -> Result<bool, Stop>;
    fn order(&mut self, left: &Value, right: &Value) -> Result<i64, Stop>;
    fn is_strict(&self) -> bool;
    fn object(&mut self, object: &Object) -> Result<View, Stop>;
    fn class(&mut self, name: &str, loads: bool) -> Result<Option<Class>, Stop>;
    fn is_a(&mut self, class: &str, parent: &str) -> Result<bool, Stop>;
    fn methods(&mut self, class: &str) -> Result<Vec<Method>, Stop>;
    fn properties(&mut self, class: &str) -> Result<Vec<Field>, Stop>;
    fn alias(&mut self, class: &str, alias: &str) -> Result<bool, Stop>;
    fn has_function(&self, name: &str) -> bool;
    fn constant(&mut self, name: &str) -> Result<Option<Value>, Stop>;
    fn define(&mut self, name: &str, value: Value) -> Result<bool, Stop>;
    fn frames(&self) -> Vec<Frame>;
    fn variables(&mut self) -> Result<Vec<(Name, Slot)>, Stop>;
    fn trigger(&mut self, level: i64, message: &str) -> Result<(), Stop>;
    fn reporting(&mut self, level: Option<i64>) -> i64;
    fn set_handler(&mut self, handler: Handler, value: Option<Value>, levels: i64) -> Result<Value, Stop>;
    fn restore_handler(&mut self, handler: Handler);
    fn add_loader(&mut self, loader: Value, is_first: bool) -> Result<(), Stop>;
    fn collect_cycles(&mut self) -> Result<i64, Stop>;
}

#[derive(Clone, Copy, Debug)]
pub struct Parameter {
    pub name: &'static str,
    pub by_reference: bool,
    pub is_optional: bool,
    pub is_variadic: bool,
}

pub type Body = Box<dyn Fn(&mut dyn Machine, &mut Vec<Option<Value>>) -> Result<Value, Stop>>;

pub struct Function {
    pub parameters: Vec<Parameter>,
    pub body: Body,
}

pub trait Library {
    fn function(&self, name: &str) -> Option<&Function>;
}

pub struct NoLibrary;

impl Library for NoLibrary {
    fn function(&self, _: &str) -> Option<&Function> {
        None
    }
}
