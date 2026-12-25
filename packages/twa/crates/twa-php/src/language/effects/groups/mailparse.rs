use super::super::class::{Class::Reads, INPUT, OUTPUT, PURE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["mailparse"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (INPUT, &["mailparse_determine_best_xfer_encoding", "mailparse_msg_parse_file"]),
            (OUTPUT, &["mailparse_msg_extract_part"]),
            (
                Reads(&[Input, Output]),
                &["mailparse_msg_extract_part_file", "mailparse_msg_extract_whole_part_file", "mailparse_stream_encode", "mailparse_uudecode_all"],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
