mod backtrace;
mod call;
mod callback;
mod callback_functions;
mod class_functions;
mod constant_functions;
mod count;
mod dump;
mod ends;
mod error_functions;
mod export;
mod format;
mod frame_functions;
mod kind;
mod member_functions;
mod pointer;
mod print;
mod range;
#[cfg(test)]
mod script_tests;
mod select;
mod signature;
#[cfg(test)]
mod tests;
mod text_functions;
mod weak;

use call::Call;
use interpreter::host::{Function, Library, Stop};
use interpreter::value::Value;
use std::collections::HashMap;

pub type Body = fn(&mut Call) -> Result<Value, Stop>;
pub type Entry = (&'static str, Body);

const GROUPS: [&[Entry]; 18] = [
    backtrace::FUNCTIONS,
    callback_functions::FUNCTIONS,
    class_functions::FUNCTIONS,
    constant_functions::FUNCTIONS,
    count::FUNCTIONS,
    dump::FUNCTIONS,
    ends::FUNCTIONS,
    error_functions::FUNCTIONS,
    export::FUNCTIONS,
    format::FUNCTIONS,
    frame_functions::FUNCTIONS,
    kind::FUNCTIONS,
    member_functions::FUNCTIONS,
    pointer::FUNCTIONS,
    print::FUNCTIONS,
    range::FUNCTIONS,
    select::FUNCTIONS,
    text_functions::FUNCTIONS,
];

pub struct Shelf(HashMap<&'static str, Function>);

impl Shelf {
    pub fn new() -> Self {
        Self(GROUPS.into_iter().flatten().map(|(signature, body)| signature::function(signature, *body)).collect())
    }
}

impl Library for Shelf {
    fn function(&self, name: &str) -> Option<&Function> {
        self.0.get(name)
    }
}
