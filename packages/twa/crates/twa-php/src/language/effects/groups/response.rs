use super::super::class::{Class::Reads, ENVIRONMENT, INPUT, OUTPUT, SHARED_STATE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (INPUT, &["apache_request_headers", "get_browser", "getallheaders", "http_get_last_response_headers", "request_parse_body"]),
            (
                OUTPUT,
                &[
                    "debug_zval_dump",
                    "flush",
                    "header",
                    "header_remove",
                    "highlight_string",
                    "ob_end_flush",
                    "ob_flush",
                    "ob_get_flush",
                    "ob_implicit_flush",
                    "phpcredits",
                    "phpinfo",
                    "printf",
                    "setcookie",
                    "setrawcookie",
                    "vprintf",
                ],
            ),
            (Reads(&[Input, Output]), &["highlight_file", "show_source"]),
            (ENVIRONMENT, &["connection_aborted", "connection_status"]),
            (
                SHARED_STATE,
                &[
                    "header_register_callback",
                    "headers_list",
                    "headers_sent",
                    "http_clear_last_response_headers",
                    "http_response_code",
                    "ignore_user_abort",
                    "ob_clean",
                    "ob_end_clean",
                    "ob_get_clean",
                    "ob_get_contents",
                    "ob_get_length",
                    "ob_get_level",
                    "ob_get_status",
                    "ob_list_handlers",
                    "ob_start",
                    "output_add_rewrite_var",
                    "output_reset_rewrite_vars",
                ],
            ),
        ],
    },
    constants: Rows { other: None, rows: &[] },
};
