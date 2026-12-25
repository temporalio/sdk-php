use super::super::class::PURE;
use super::super::group::{Group, Rows};

pub const GROUP: Group =
    Group { extensions: &["mago_prelude_mago"], functions: Rows { other: Some(PURE), rows: &[] }, constants: Rows { other: Some(PURE), rows: &[] } };
