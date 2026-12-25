use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{Above, Always, Below, Empty, Given, NoEncoding};

pub const ROWS: &[Fact] = &[
    row("mb_check_encoding").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_chr").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_convert_case").raises(&[(Always, "ValueError")]),
    row("mb_convert_encoding").raises(&[(Always, "ValueError")]),
    row("mb_detect_encoding").raises(&[(Given(1), "ValueError")]),
    row("mb_lcfirst").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_ord").raises(&[(Empty(0), "ValueError"), (NoEncoding(1), "ValueError")]),
    row("mb_scrub").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_str_pad").raises(&[(Always, "ValueError")]),
    row("mb_str_split").gives(Gives::ArrayOf(Types::TEXT)).raises(&[
        (Below(1, 1), "ValueError"),
        (Above(1, 1 << 29), "ValueError"),
        (NoEncoding(2), "ValueError"),
    ]),
    row("mb_strimwidth").raises(&[(Always, "ValueError")]),
    row("mb_stripos").raises(&[(Given(2), "ValueError"), (NoEncoding(3), "ValueError")]),
    row("mb_strlen").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_strpos").raises(&[(Given(2), "ValueError"), (NoEncoding(3), "ValueError")]),
    row("mb_strrpos").raises(&[(Given(2), "ValueError"), (NoEncoding(3), "ValueError")]),
    row("mb_strstr").raises(&[(NoEncoding(3), "ValueError")]),
    row("mb_strtolower").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_strtoupper").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_strwidth").raises(&[(NoEncoding(1), "ValueError")]),
    row("mb_substr").raises(&[(Below(1, -LARGE), "ValueError"), (Below(2, -LARGE), "ValueError"), (NoEncoding(3), "ValueError")]),
    row("mb_substr_count").raises(&[(Empty(1), "ValueError"), (NoEncoding(2), "ValueError")]),
    row("mb_trim").raises(&[(NoEncoding(2), "ValueError")]),
    row("mb_ucfirst").raises(&[(NoEncoding(1), "ValueError")]),
];

const LARGE: i64 = 1 << 62;
