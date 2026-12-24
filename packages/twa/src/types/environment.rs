use super::shape::Type;
use crate::ast::{Expr, Function, Node};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Environment {
    pub class: String,
    pub scope: String,
    pub function: Rc<Function>,
    pub parameters: HashMap<String, Type>,
    pub parent: Option<Rc<Environment>>,
    pub input: RefCell<Option<Rc<Input>>>,
    pub(super) resolved: RefCell<HashMap<String, Type>>,
    pub(super) children: RefCell<HashMap<*const Function, Rc<Environment>>>,
}

pub struct Input {
    pub kind: &'static str,
    pub values: Option<Rc<Vec<Value>>>,
}

impl Environment {
    pub fn new(class: &str, scope: String, function: Rc<Function>, parameters: HashMap<String, Type>, parent: Option<Rc<Self>>) -> Rc<Self> {
        let nested = |input: &Rc<Input>| Rc::new(Input { kind: if input.kind == "update" { "scope" } else { input.kind }, values: input.values.clone() });
        let input = RefCell::new(parent.as_ref().and_then(|parent| parent.input.borrow().as_ref().map(nested)));
        Rc::new(Self { class: class.into(), scope, function, parameters, parent, input, resolved: RefCell::default(), children: RefCell::default() })
    }

    pub fn constant_scope(&self, expression: &Expr) -> &str {
        match &expression.node {
            Node::ClassConstant { class, .. } if class == "static" => &self.class,
            _ => &self.scope,
        }
    }

    pub fn child(self: &Rc<Self>, function: &Rc<Function>) -> Rc<Self> {
        let child = || Self::new(&self.class, self.scope.clone(), function.clone(), HashMap::new(), Some(self.clone()));

        self.children.borrow_mut().entry(Rc::as_ptr(function)).or_insert_with(child).clone()
    }

    pub(super) fn lineage(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |environment| environment.parent.as_deref())
    }
}
