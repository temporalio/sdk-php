use super::super::class::{ENVIRONMENT, OUTPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["mbstring"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (
                SETTING,
                &[
                    "mb_decode_mimeheader",
                    "mb_encode_mimeheader",
                    "mb_ereg",
                    "mb_ereg_match",
                    "mb_ereg_replace",
                    "mb_ereg_replace_callback",
                    "mb_eregi",
                    "mb_eregi_replace",
                    "mb_output_handler",
                    "mb_parse_str",
                    "mb_split",
                ],
            ),
            (ENVIRONMENT, &["mb_get_info", "mb_http_input"]),
            (SHARED_STATE, &["mb_ereg_search*", "mbereg_search_setpos"]),
            (OUTPUT, &["mb_send_mail"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["MB_ONIGURUMA_VERSION"])] },
};
