use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["posix"],
    functions: Rows {
        other: Some(ENVIRONMENT),
        rows: &[
            (INPUT, &["posix_access", "posix_eaccess"]),
            (OUTPUT, &["posix_kill", "posix_mkfifo", "posix_mknod"]),
            (SETTING, &["posix_strerror"]),
            (SHARED_STATE, &["posix_initgroups", "posix_set*"]),
        ],
    },
    constants: Rows { other: Some(SETTING), rows: &[(PURE, &["POSIX_F_OK", "POSIX_R_OK", "POSIX_S_*", "POSIX_W_OK", "POSIX_X_OK"])] },
};
