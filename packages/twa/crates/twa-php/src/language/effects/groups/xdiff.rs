use super::super::class::{Class::Reads, INPUT, PURE};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Input, Output};

pub const GROUP: Group = Group {
    extensions: &["xdiff"],
    functions: Rows { other: Some(PURE), rows: &[(INPUT, &["xdiff_file_bdiff_size"]), (Reads(&[Input, Output]), &["xdiff_file_*"])] },
    constants: Rows { other: Some(PURE), rows: &[] },
};
