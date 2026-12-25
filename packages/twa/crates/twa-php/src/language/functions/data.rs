use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{Above, Always, Below, CanBe, False, Flag, Given};
use twa_ir::effect::Read::Output;

const THROWS_ON_ERROR: i64 = 1 << 22;
const DEEPEST: i64 = 2_147_483_647;

pub const ROWS: &[Fact] = &[
    row("json_decode").raises(&[(Below(2, 1), "ValueError"), (Above(2, DEEPEST), "ValueError"), (Flag(3, THROWS_ON_ERROR), "JsonException")]),
    row("json_encode").raises(&[(Below(2, 0), "ValueError"), (Above(2, DEEPEST), "ValueError"), (Flag(1, THROWS_ON_ERROR), "JsonException")]),
    row("json_last_error"),
    row("json_last_error_msg"),
    row("json_validate").raises(&[(Given(1), "ValueError"), (Given(2), "ValueError")]),
    row("hash").raises(&[(Always, "ValueError")]),
    row("hash_algos").gives(Gives::ArrayOf(Types::TEXT)),
    row("hash_hmac").raises(&[(Always, "ValueError")]),
    row("hash_hmac_algos").gives(Gives::ArrayOf(Types::TEXT)),
    row("parse_url").gives(Gives::Types(Types::PLAIN)).raises(&[(Below(1, -1), "ValueError"), (Above(1, 7), "ValueError")]),
    row("var_export").raises(&[(Always, "Error")]).reads(&[(False(1), Output)]),
    row("print_r").reads(&[(False(1), Output)]),
    row("var_dump").reads(&[(Always, Output)]),
    row("serialize").raises(&[(CanBe(0, Types::ANY_OBJECT), "Exception")]),
    row("error_log").raises(&[(Given(1), "ValueError"), (Given(2), "ValueError")]).reads(&[(Always, Output)]),
];
