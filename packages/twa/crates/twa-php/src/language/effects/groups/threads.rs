use super::super::class::{Class::NotKnown, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["parallel", "pthreads"],
    functions: Rows { other: Some(SHARED_STATE), rows: &[(NotKnown("the class of the object decides"), &["collectable::isgarbage"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
