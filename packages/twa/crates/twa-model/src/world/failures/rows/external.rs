use super::Class::Possible;
use super::{Row, Shape, each};

const RECEIVER: &str = "a workflow that is closed, does not exist or is at its limit of signals";

pub const ROWS: &[Row] = &[Row(Shape::Application(false), each, Possible(RECEIVER))];
