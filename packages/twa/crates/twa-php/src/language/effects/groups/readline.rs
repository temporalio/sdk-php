use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["readline"],
    functions: Rows {
        other: Some(SHARED_STATE),
        rows: &[
            (INPUT, &["readline", "readline_callback_read_char", "readline_read_history"]),
            (OUTPUT, &["readline_callback_handler_install", "readline_on_new_line", "readline_redisplay", "readline_write_history"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["READLINE_LIB"])] },
};
