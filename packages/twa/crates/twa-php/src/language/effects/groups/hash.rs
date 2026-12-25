use super::super::class::{INPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["hash"],
    functions: Rows { other: Some(PURE), rows: &[(INPUT, &["hash_file", "hash_hmac_file", "hash_update_file", "hash_update_stream"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
