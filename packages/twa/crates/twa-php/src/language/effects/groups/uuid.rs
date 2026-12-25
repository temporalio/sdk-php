use super::super::class::{ENVIRONMENT, PURE, RANDOM};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["uuid"],
    functions: Rows { other: Some(PURE), rows: &[(RANDOM, &["uuid_create"]), (ENVIRONMENT, &["uuid_mac"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
