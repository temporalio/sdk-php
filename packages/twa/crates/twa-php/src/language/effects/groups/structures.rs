use super::super::class::{Class::NotKnown, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["ds", "uri"],
    functions: Rows { other: Some(PURE), rows: &[(NotKnown("the class of the object decides"), &["ds\\collection::*", "ds\\hashable::*", "ds\\sequence::*"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
