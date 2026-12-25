mod class;
pub(crate) mod expression;
mod function;
mod hint;
mod search;
mod statement;

use std::fmt;
use std::ops::Range;
use std::rc::Rc;

pub use class::{Alias, Class, ClassKind, Constant, Property, Visibility};
pub use expression::{Argument, Arm, Cast, Expr, Item, Node, Operator, Part};
pub use function::{Attribute, Function, Parameter, Shape, Use};
pub use hint::Hint;
pub use statement::{Case, Catch, Kind, Statement};

#[derive(Clone)]
pub struct At {
    pub file: Rc<str>,
    pub line: u32,
    pub span: Range<u32>,
}

impl fmt::Debug for At {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("At")
    }
}
