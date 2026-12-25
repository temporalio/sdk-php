use super::super::class::{ENVIRONMENT, INPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["filter"],
    functions: Rows { other: Some(PURE), rows: &[(INPUT, &["filter_has_var", "filter_input", "filter_input_array"]), (ENVIRONMENT, &["filter_list"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
