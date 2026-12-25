use super::cases::Cases;
use crate::index::scope::Scope;
use crate::language::{Function, Loop};
use crate::late::{Iteration, Routine};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};

const FIRST: u32 = 1 << 31;

#[derive(Clone)]
pub enum Made {
    Routine(Rc<Routine>),
    Shared { key: Name, routine: Rc<Routine> },
    Within { key: Name, function: FunctionId, routine: Rc<Routine> },
    Scoped { function: FunctionId, scope: Rc<Scope>, called: Name, given: Option<FunctionId> },
    Outside(FunctionId),
    Native(Function),
    Library { class: Name, method: Name },
    Loop(Loop),
    Turn { iteration: Iteration, is_shared: bool },
    Following,
    Absent,
    Case { class: Name, name: Name },
    Cases { class: Name, kind: Cases },
    File { main: FunctionId, path: Name, is_once: bool },
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Scoped(FunctionId, Name, Name, Option<FunctionId>),
    Outside(FunctionId),
    Native(&'static str),
    Library(Name, Name),
    Loop(String),
    Turn(Iteration, bool),
    Following,
    Absent,
    Case(Name, Name),
    Cases(Name, Cases),
    File(FunctionId, bool),
    Shared(Name),
}

#[derive(Default)]
pub struct Table {
    all: RefCell<Vec<Made>>,
    ids: RefCell<HashMap<Key, FunctionId>>,
}

impl Made {
    fn key(&self) -> Option<Key> {
        match self {
            Self::Routine(_) => None,
            Self::Shared { key, .. } | Self::Within { key, .. } => Some(Key::Shared(key.clone())),
            Self::Scoped { function, scope, called, given } => Some(Key::Scoped(*function, scope.class.clone(), called.clone(), *given)),
            Self::Outside(function) => Some(Key::Outside(*function)),
            Self::Native(function) => Some(Key::Native(function.name())),
            Self::Library { class, method } => Some(Key::Library(class.clone(), method.clone())),
            Self::Turn { iteration, is_shared } => Some(Key::Turn(*iteration, *is_shared)),
            Self::Following => Some(Key::Following),
            Self::Absent => Some(Key::Absent),
            Self::Case { class, name } => Some(Key::Case(class.clone(), name.clone())),
            Self::Cases { class, kind } => Some(Key::Cases(class.clone(), *kind)),
            Self::File { main, is_once, .. } => Some(Key::File(*main, *is_once)),
            Self::Loop(own) => Some(Key::Loop(format!("{own:?}"))),
        }
    }
}

impl Table {
    pub fn add(&self, made: Made) -> FunctionId {
        let key = made.key();
        let new = || {
            let mut all = self.all.borrow_mut();
            all.push(made);

            FunctionId(FIRST + u32::try_from(all.len() - 1).expect("fewer than 2^31 routines"))
        };

        match key {
            Some(key) => *self.ids.borrow_mut().entry(key).or_insert_with(new),
            None => new(),
        }
    }

    pub fn get(&self, function: FunctionId) -> Option<Made> {
        function.0.checked_sub(FIRST).map(|position| self.all.borrow()[position as usize].clone())
    }
}
