use super::super::class::{ENVIRONMENT, INPUT, PURE, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["tidy"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (INPUT, &["tidy::parsefile", "tidy::repairfile", "tidy_parse_file", "tidy_repair_file"]),
            (ENVIRONMENT, &["tidy::getrelease", "tidy_get_release"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(SETTING, &["TIDY_TAG_*"])] },
};
