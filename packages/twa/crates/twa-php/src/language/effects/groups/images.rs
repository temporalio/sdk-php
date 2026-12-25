use super::super::class::{Class::Reads, ENVIRONMENT, INPUT, PURE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (PURE, &["getimagesizefromstring", "image_type_to_extension", "image_type_to_mime_type", "iptcparse"]),
            (INPUT, &["getimagesize"]),
            (Reads(&[Input, Output]), &["iptcembed"]),
        ],
    },
    constants: Rows { other: None, rows: &[(ENVIRONMENT, &["IMAGETYPE_COUNT"])] },
};
