use super::super::class::PURE;
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[(
            PURE,
            &["array_column", "array_merge_recursive", "array_replace_recursive", "array_walk_recursive", "compact", "extract", "sortdirection::cases"],
        )],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
