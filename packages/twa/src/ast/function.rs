use super::At;
use super::expression::{Argument, Expr};
use super::hint::Hint;
use super::statement::Statement;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Function {
    pub at: At,
    pub shape: Shape,
    pub name: String,
    pub scope: String,
    pub attributes: Vec<Attribute>,
    pub parameters: Vec<Parameter>,
    pub uses: Vec<Use>,
    pub result: Option<Hint>,
    pub doc_result: Option<Hint>,
    pub templates: Vec<(String, String)>,
    pub reference: Option<Box<Expr>>,
    pub body: Vec<Statement>,
    pub is_abstract: bool,
    pub is_static: bool,
    pub is_public: bool,
    pub is_private: bool,
    pub pairs: Option<Rc<Function>>,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub at: At,
    pub name: String,
    pub hint: Option<Hint>,
    pub default: Option<Expr>,
    pub variadic: bool,
    pub by_reference: bool,
    pub promoted: bool,
    pub element_of: Option<Rc<Expr>>,
}

#[derive(Clone, Debug)]
pub struct Use {
    pub name: String,
    pub by_reference: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Method,
    Closure,
    Arrow,
}

#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: String,
    pub arguments: Vec<Argument>,
}
