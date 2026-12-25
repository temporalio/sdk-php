use super::super::class::{Class::NotKnown, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["random"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (RANDOM, &["random\\engine\\secure::generate"]),
            (SHARED_STATE, &["mt_srand", "srand"]),
            (NotKnown("the class of the object decides"), &["random\\engine::generate"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
