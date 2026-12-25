use super::super::class::{ENVIRONMENT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["libxml"],
    functions: Rows { other: Some(SHARED_STATE), rows: &[(PURE, &["libxml_clear_errors", "libxml_get_errors", "libxml_get_last_error"])] },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["LIBXML_DOTTED_VERSION", "LIBXML_LOADED_VERSION", "LIBXML_VERSION"])] },
};
