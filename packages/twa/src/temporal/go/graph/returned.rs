use crate::ir::{Ir, Place, Value};
use std::collections::HashMap;

type Result = (u32, u32);

pub struct Returned<'i>(HashMap<Result, Vec<&'i Value>>);

impl<'i> Returned<'i> {
    pub fn new(ir: &'i Ir) -> Self {
        let mut returned: HashMap<_, Vec<_>> = HashMap::new();
        let stored = ir.stored.iter();
        for stored in stored.filter(|stored| stored.into == Place::Result) {
            let result = (stored.caller, stored.position);
            returned.entry(result).or_default().push(&stored.value);
        }
        Self(returned)
    }

    pub fn of(&self, result: Result) -> Option<&[&'i Value]> {
        self.0.get(&result).map(Vec::as_slice)
    }
}
