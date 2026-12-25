use super::At;
use super::function::Function;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Expr {
    pub at: At,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub enum Node {
    Null,
    Bool(bool),
    Int(i64),
    Float(String),
    String(String),
    Interpolated(Vec<Part>),
    ClassConstant { class: String, name: String },
    ClassOf(Box<Expr>),
    Clone(Box<Expr>),
    Array(Vec<Option<Item>>),
    Variable(String),
    Assign(Box<Expr>, Box<Expr>),
    Compound(Operator, Box<Expr>, Box<Expr>),
    Increment { target: Box<Expr>, step: i64, prefix: bool },
    Property { owner: Box<Expr>, name: String, nullsafe: bool },
    Index { array: Box<Expr>, key: Option<Box<Expr>> },
    Yield(Option<Box<Expr>>),
    YieldFrom(Box<Expr>),
    Binary(Operator, Box<Expr>, Box<Expr>),
    Negate(Box<Expr>),
    Not(Box<Expr>),
    Cast(Cast, Box<Expr>),
    Empty(Box<Expr>),
    Isset(Vec<Expr>),
    InstanceOf(Box<Expr>, String),
    Ternary { condition: Box<Expr>, then: Box<Expr>, otherwise: Box<Expr> },
    Match { subject: Box<Expr>, arms: Vec<Arm>, default: Option<Box<Expr>> },
    Throw(Box<Expr>),
    Closure(Rc<Function>),
    New { class: String, arguments: Vec<Argument> },
    Method { owner: Box<Expr>, name: String, arguments: Vec<Argument> },
    MethodReference { owner: Box<Expr>, name: String },
    StaticMethod { class: String, name: String, arguments: Vec<Argument> },
    StaticProperty { class: String, name: String },
    StaticVariable(String),
    Function { name: String, fallback: Option<Box<str>>, arguments: Vec<Argument> },
    Invoke { callee: Box<Expr>, arguments: Vec<Argument> },
    Unpack(Box<Expr>),
    Reference { variable: Box<Expr>, method: String, parameter: String },
    Unknown(&'static str),
    Exit,
    Unsupported(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    Spaceship,
    InstanceOf,
    Xor,
    Concat,
    Coalesce,
    Equal,
    NotEqual,
    Identical,
    NotIdentical,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    And,
    Or,
}

#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    Value(Expr),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Argument {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub conditions: Vec<Expr>,
    pub body: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    Bool,
    Int,
    Float,
    String,
    Array,
    Object,
}
