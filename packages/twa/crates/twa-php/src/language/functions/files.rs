use super::super::types::Types;
use super::fact::{Fact, row};
use super::when::When::{CanBe, OutsideMemory};
use twa_ir::effect::Read::Input;

pub const ROWS: &[Fact] = &[
    row("finfo::__construct").can_raise_anything().reads(&[(CanBe(1, Types::TEXT), Input)]),
    row("finfo_open").can_raise_anything().reads(&[(CanBe(1, Types::TEXT), Input)]),
    row("fopen").can_raise_anything().reads(&[(OutsideMemory(0), Input)]),
    row("imagick::__construct").can_raise_anything().reads(&[(CanBe(0, Types::TEXT), Input), (CanBe(0, Types::ARRAY), Input)]),
];
