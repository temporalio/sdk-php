use super::super::class::{Class::NotKnown, PURE, RANDOM, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (
                PURE,
                &[
                    "clamp",
                    "forward_static_call",
                    "forward_static_call_array",
                    "fpow",
                    "generator::*",
                    "get_html_translation_table",
                    "get_magic_quotes_runtime",
                    "get_mangled_object_vars",
                    "is_callable",
                    "is_real",
                    "pack",
                    "pow",
                    "roundingmode::cases",
                    "settype",
                    "substr_replace",
                    "unpack",
                ],
            ),
            (SETTING, &["http_build_query", "parse_str", "sscanf", "str_getcsv", "str_word_count", "strptime"]),
            (RANDOM, &["str_shuffle"]),
            (NotKnown("the name decides which constant is read"), &["constant"]),
            (NotKnown("the classes in the text decide which code runs"), &["unserialize"]),
        ],
    },
    constants: Rows { other: None, rows: &[] },
};
