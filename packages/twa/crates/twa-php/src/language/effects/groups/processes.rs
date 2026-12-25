use super::super::class::{INPUT, OUTPUT, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (SETTING, &["escapeshellarg", "escapeshellcmd"]),
            (INPUT, &["proc_get_status"]),
            (
                OUTPUT,
                &[
                    "exec",
                    "passthru",
                    "popen",
                    "proc_close",
                    "proc_nice",
                    "proc_open",
                    "proc_terminate",
                    "sapi_windows_generate_ctrl_event",
                    "shell_exec",
                    "system",
                ],
            ),
        ],
    },
    constants: Rows { other: None, rows: &[] },
};
