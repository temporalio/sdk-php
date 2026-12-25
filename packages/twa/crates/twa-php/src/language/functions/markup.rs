use super::super::types::Types;
use super::fact::{Fact, row};
use super::when::When::{self, CanBe, Flag, NoneOf};
use twa_ir::effect::Read::{self, Input, Output, Setting};

const LOADS_FILES: i64 = 1054;
const TIDY: &[(When, Read)] = &[(CanBe(1, Types::TEXT), Input), (When::Always, Setting)];
const SAVED: &[(When, Read)] = &[(CanBe(0, Types::TEXT), Output)];

pub const ROWS: &[Fact] = &[
    row("dom\\xmldocument::createfromstring").can_raise_anything().reads(&[(Flag(1, LOADS_FILES), Input)]),
    row("domdocument::loadxml").can_raise_anything().reads(&[(Flag(1, LOADS_FILES), Input)]),
    row("simplexml_load_string").can_raise_anything().reads(&[(Flag(2, LOADS_FILES), Input)]),
    row("simplexmlelement::__construct").can_raise_anything().reads(&[(Flag(1, LOADS_FILES), Input), (NoneOf(2, &[0]), Input)]),
    row("simplexmlelement::asxml").can_raise_anything().reads(SAVED),
    row("simplexmlelement::savexml").can_raise_anything().reads(SAVED),
    row("tidy::__construct").can_raise_anything().reads(&[(CanBe(0, Types::TEXT), Input), (CanBe(1, Types::TEXT), Input), (When::Always, Setting)]),
    row("tidy::parsestring").can_raise_anything().reads(TIDY),
    row("tidy::repairstring").can_raise_anything().reads(TIDY),
    row("tidy_parse_string").can_raise_anything().reads(TIDY),
    row("tidy_repair_string").can_raise_anything().reads(TIDY),
    row("xmlreader::fromstring").can_raise_anything().reads(&[(Flag(2, LOADS_FILES), Input)]),
    row("xmlreader::xml").can_raise_anything().reads(&[(Flag(2, LOADS_FILES), Input)]),
];
