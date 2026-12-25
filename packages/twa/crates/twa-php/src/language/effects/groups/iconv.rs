use super::super::class::{ENVIRONMENT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["iconv"],
    functions: Rows {
        other: Some(PURE),
        rows: &[(SETTING, &["iconv_get_encoding", "iconv_mime_encode", "ob_iconv_handler"]), (SHARED_STATE, &["iconv_set_encoding"])],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["ICONV_IMPL", "ICONV_VERSION"])] },
};
