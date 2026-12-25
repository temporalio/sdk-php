use super::At;
use super::expression::Expr;
use super::function::{Attribute, Function};
use super::hint::Hint;
use std::rc::Rc;

#[derive(Debug)]
pub struct Class {
    pub name: String,
    pub file: Rc<str>,
    pub line: u32,
    pub kind: ClassKind,
    pub attributes: Vec<Attribute>,
    pub parents: Vec<String>,
    pub base: Option<String>,
    pub traits: Vec<String>,
    pub methods: Vec<Rc<Function>>,
    pub properties: Vec<Property>,
    pub constants: Vec<Constant>,
    pub doc_methods: Vec<(String, Hint)>,
    pub aliases: Vec<Alias>,
    pub is_abstract: bool,
    pub is_final: bool,
    pub is_readonly: bool,
    pub invalid: Option<At>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Enum,
    Trait,
}

#[derive(Clone, Debug)]
pub struct Property {
    pub at: At,
    pub name: String,
    pub scope: String,
    pub attributes: Vec<Attribute>,
    pub hint: Option<Hint>,
    pub doc: Option<Hint>,
    pub default: Option<Expr>,
    pub is_public: bool,
    pub is_private: bool,
    pub is_static: bool,
    pub is_readonly: bool,
    pub is_hooked: bool,
    pub has_hook_body: bool,
}

#[derive(Clone, Debug)]
pub struct Constant {
    pub name: String,
    pub hint: Option<Hint>,
    pub value: Option<Expr>,
    pub is_case: bool,
    pub is_private: bool,
}

#[derive(Clone, Debug)]
pub struct Alias {
    pub source: Option<String>,
    pub method: String,
    pub name: String,
    pub visibility: Option<Visibility>,
}

#[derive(Clone, Copy, Debug)]
pub struct Visibility {
    pub is_public: bool,
    pub is_private: bool,
}
