use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{Always, Given};

pub const ROWS: &[Fact] = &[
    row("preg_grep").gives(Gives::ItemsOf(&[1])),
    row("preg_last_error"),
    row("preg_last_error_msg"),
    row("preg_match").raises(&[(Given(3), "ValueError")]).writes(Gives::ArrayOrOld(PARTS, 2)),
    row("preg_match_all").raises(&[(Given(3), "ValueError")]).writes(Gives::ArrayOrOld(PARTS, 2)),
    row("preg_quote"),
    row("preg_replace").raises(&[(Always, "TypeError")]).writes(Gives::Types(Types::INT)),
    row("preg_split"),
];

const PARTS: Types = Types::PLAIN;
