use super::super::class::{ENVIRONMENT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["apcu", "shmop", "sync", "sysvmsg", "sysvsem", "sysvshm", "wincache", "xcache", "zend-cache"],
    functions: Rows { other: Some(SHARED_STATE), rows: &[(ENVIRONMENT, &["apcu_enabled"])] },
    constants: Rows { other: Some(PURE), rows: &[(SETTING, &["MSG_EAGAIN", "MSG_ENOMSG"])] },
};
