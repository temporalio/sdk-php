mod arguments;
mod calls;
mod chain;
mod choices;
mod errors;
mod expressions;
mod functions;
mod loops;
mod matches;
mod names;
mod reads;
mod references;
mod sites;
mod statements;
mod tests;
mod writes;

use super::body::Body;
use crate::flow::{Action, Step};
use crate::graph::Reason;
use chain::Open;
use loops::Level;
use mago_span::HasSpan;
use sites::Sites;

pub use matches::incomplete_matches;

const ANY_VARIABLE: Reason = "the name of the variable is not known";
const ANY_PROPERTY: Reason = "the name of the property is not known";
const ANY_CODE: Reason = "the code is a text";
const NO_NAME: Reason = "the code changes a value that has no name";
const NO_PLACE: Reason = "the call has no place in the tree";
const NO_SYNTAX: Reason = "the syntax is not known";
const REFERENCE: Reason = "a reference gives one value two names";
const THE_END: Reason = "the program ends";

pub struct Reader<'b, 'c, 'arena> {
    body: &'b Body<'c, 'arena>,
    sites: Sites<'b>,
    steps: Vec<Step>,
    open: Vec<Open>,
    levels: Vec<Level>,
    caught: Vec<Option<String>>,
    yields: u32,
    made: u32,
}

impl<'b, 'c, 'arena> Reader<'b, 'c, 'arena> {
    pub fn new(body: &'b Body<'c, 'arena>, sites: Sites<'b>) -> Self {
        Self {
            body,
            sites,
            steps: vec![],
            open: vec![],
            levels: vec![],
            caught: vec![],
            yields: 0,
            made: 0,
        }
    }

    fn step(&mut self, at: &impl HasSpan, action: Action) {
        let line = self.body.line(at.span());
        self.steps.push(Step { line, action });
    }

    fn branch<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> (Vec<Step>, T) {
        let outer = std::mem::take(&mut self.steps);
        let result = read(self);
        (std::mem::replace(&mut self.steps, outer), result)
    }
}
