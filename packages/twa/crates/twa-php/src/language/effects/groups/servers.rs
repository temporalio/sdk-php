use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["apache", "fpm", "frankenphp"],
    functions: Rows {
        other: Some(OUTPUT),
        rows: &[
            (INPUT, &["apache_lookup_uri", "frankenphp_handle_request", "frankenphp_request_headers"]),
            (ENVIRONMENT, &["apache_get_modules", "apache_get_version", "apache_getenv", "fpm_get_status"]),
            (SHARED_STATE, &["apache_note", "apache_reset_timeout", "apache_response_headers", "apache_setenv", "frankenphp_response_headers"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
