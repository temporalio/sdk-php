use super::super::class::{ENVIRONMENT, INPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["opcache", "uopz", "opentelemetry"],
    functions: Rows {
        other: Some(SHARED_STATE),
        rows: &[
            (PURE, &["uopz_call_user_func", "uopz_call_user_func_array"]),
            (INPUT, &["opcache_compile_file"]),
            (ENVIRONMENT, &["opcache_get_configuration", "opcache_get_status", "opcache_is_script_cached", "opcache_is_script_cached_in_file_cache"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
