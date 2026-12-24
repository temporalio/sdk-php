use crate::error::{Error, Result};
use crate::types::{Kind, Type};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const MOST_ROUNDS: usize = 8;

#[derive(Default)]
pub struct Cycles {
    is_open: Cell<bool>,
    assumed: RefCell<HashMap<String, Type>>,
}

impl Cycles {
    pub fn mark(&self) {
        self.is_open.set(true);
    }

    pub fn assumed(&self, key: &str) -> Type {
        let assumed = self.assumed.borrow().get(key).cloned();
        self.is_open.set(self.is_open.get() || assumed.is_some());

        assumed.unwrap_or_else(|| Kind::Never.into())
    }

    pub fn settle(&self, key: &str, infer: impl Fn() -> Result<(Type, bool)>) -> Result<(Type, bool)> {
        for _ in 0..MOST_ROUNDS {
            let (result, is_final) = infer()?;
            let is_stable = self.assumed.borrow().get(key).is_some_and(|assumed| assumed.is_as_known_as(&result));
            if !self.is_open.get() || is_stable {
                self.assumed.borrow_mut().remove(key);
                self.is_open.set(self.is_open.get() && !is_final);
                return Ok((result, is_final));
            }
            self.assumed.borrow_mut().insert(key.into(), result);
        }

        Err(Error::Project("Unsupported variable with a type that depends on itself".into()))
    }
}
