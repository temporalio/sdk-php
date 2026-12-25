use super::super::types::Types;
use super::fact::{Fact, row};
use super::when::When::{self, Always, CanBe, Given, Missing, OtherText};
use twa_ir::effect::Read::{self, Environment, Setting, SharedState};

const CHANGED_OR_READ: &[(When, Read)] = &[(CanBe(0, Types::KEY), SharedState), (CanBe(0, Types::ARRAY), SharedState), (Missing(0), Setting)];

pub const ROWS: &[Fact] = &[
    row("bcscale").raises(&[(Given(0), "ValueError")]).reads(CHANGED_OR_READ),
    row("mb_detect_order").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_http_output").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_internal_encoding").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_language").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_regex_encoding").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_regex_set_options").can_raise_anything().reads(CHANGED_OR_READ),
    row("mb_substitute_character").can_raise_anything().reads(CHANGED_OR_READ),
    row("setlocale").can_raise_anything().reads(&[(OtherText(1, "0"), SharedState), (Always, Environment)]),
];
