use super::super::class::{ENVIRONMENT, INPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["memcached", "redis"],
    functions: Rows { other: Some(INPUT), rows: &[] },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["Memcached::HAVE_*"])] },
};
