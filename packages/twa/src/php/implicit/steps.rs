use Step::{Exists, Read, Remove, Write};
use foldhash::HashMap;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::Expression;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Exists,
    Read,
    Write,
    Remove,
}

pub type Steps = &'static [Step];

pub const READ: Steps = &[Read];
pub const WRITE: Steps = &[Write];
pub const READ_AND_WRITE: Steps = &[Read, Write];
pub const EXISTS: Steps = &[Exists];
pub const EXISTS_AND_READ: Steps = &[Exists, Read];
pub const EXISTS_READ_AND_WRITE: Steps = &[Exists, Read, Write];
pub const REMOVE: Steps = &[Remove];

#[derive(Default)]
pub struct Uses(HashMap<Span, Steps>);

impl Uses {
    pub fn add(&mut self, expression: &Expression, steps: Steps) {
        self.0.insert(expression.unparenthesized().span(), steps);
    }

    pub fn take(&mut self, node: &impl HasSpan, container: &Expression) -> Steps {
        let steps = self.0.remove(&node.span()).unwrap_or(READ);
        if steps.contains(&Exists) {
            self.add(container, EXISTS_AND_READ);
        }
        steps
    }
}
