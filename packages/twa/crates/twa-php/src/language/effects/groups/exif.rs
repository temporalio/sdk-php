use super::super::class::{ENVIRONMENT, INPUT, PURE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["exif", "fileinfo"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[(PURE, &["exif_tagname", "finfo::buffer", "finfo::set_flags", "finfo_buffer", "finfo_close", "finfo_set_flags"])],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["EXIF_USE_MBSTRING"])] },
};
