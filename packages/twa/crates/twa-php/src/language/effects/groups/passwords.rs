use super::super::class::{ENVIRONMENT, PURE, RANDOM};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (PURE, &["crypt", "password_get_info", "password_needs_rehash", "password_verify"]),
            (RANDOM, &["password_hash"]),
            (ENVIRONMENT, &["password_algos"]),
        ],
    },
    constants: Rows { other: None, rows: &[(ENVIRONMENT, &["PASSWORD_ARGON2_PROVIDER", "PASSWORD_BCRYPT_DEFAULT_COST"])] },
};
