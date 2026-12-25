use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["pcntl"],
    functions: Rows {
        other: Some(OUTPUT),
        rows: &[
            (PURE, &["pcntl\\qosclass::cases", "pcntl_wexitstatus", "pcntl_wif*", "pcntl_wstopsig", "pcntl_wtermsig"]),
            (INPUT, &["pcntl_sigtimedwait", "pcntl_sigwaitinfo"]),
            (SETTING, &["pcntl_strerror"]),
            (ENVIRONMENT, &["pcntl_errno", "pcntl_get_last_error", "pcntl_getcpu", "pcntl_getcpuaffinity", "pcntl_getpriority", "pcntl_getqos_class"]),
            (SHARED_STATE, &["pcntl_alarm", "pcntl_async_signals", "pcntl_signal", "pcntl_signal_dispatch", "pcntl_signal_get_handler", "pcntl_sigprocmask"]),
        ],
    },
    constants: Rows { other: Some(SETTING), rows: &[(PURE, &["Pcntl\\QosClass::*"])] },
};
