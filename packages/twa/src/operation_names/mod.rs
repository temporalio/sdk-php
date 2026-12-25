mod callbacks;
mod callers;
mod inputs;
mod origins;
mod properties;
mod reachable;
mod texts;
mod variables;

use crate::ast::Expr;
use crate::error::{Error, Result};
use crate::project::NOT_CONSTANT;
use crate::types::{Environment, Types};
use indexmap::IndexSet;
use origins::Search;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const SOME_OPERATION: &str = "some operation";

#[derive(Clone, Default)]
pub struct Names {
    pub known: IndexSet<String>,
    pub is_open: bool,
    is_constant: bool,
}

#[derive(Default)]
pub struct FoundNames(RefCell<HashMap<String, Names>>);

impl Names {
    fn open() -> Self {
        Self { is_open: true, ..Self::default() }
    }

    fn one(name: String) -> Self {
        Self { known: [name].into(), ..Self::default() }
    }

    pub fn constant(&self) -> Option<&str> {
        self.known.first().filter(|_| self.is_constant).map(String::as_str)
    }

    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.known.iter().map(String::as_str).chain(self.is_open.then_some(SOME_OPERATION))
    }
}

pub fn of(types: &Types, name: &Expr, environment: &Rc<Environment>) -> Result<Names> {
    match types.class_text(name, environment) {
        Ok(name) => Ok(Names { is_constant: true, ..Names::one(name) }),
        Err(Error::Unsupported { reason, .. }) if reason == NOT_CONSTANT => {
            Ok(remembered(types, name, environment, || Search::new(types).texts(name, environment)))
        }
        Err(error) => Err(error),
    }
}

pub fn of_child(types: &Types, stub: &Expr, environment: &Rc<Environment>) -> Names {
    remembered(types, stub, environment, || Search::new(types).child_names(stub, environment))
}

fn remembered(types: &Types, expression: &Expr, environment: &Rc<Environment>, find: impl FnOnce() -> Names) -> Names {
    let key = format!("{}:{:?} {:p} {}", expression.at.file, expression.at.span, Rc::as_ptr(&environment.function), environment.class);
    let known = types.operation_names.0.borrow().get(&key).cloned();

    known.unwrap_or_else(|| {
        let mut names = find();
        if names.known.is_empty() {
            names.is_open = true;
        }
        types.operation_names.0.borrow_mut().insert(key, names.clone());
        names
    })
}
