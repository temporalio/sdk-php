use super::super::class::{Class::NotKnown, ENVIRONMENT, INPUT, OUTPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["ast", "ffi", "lua", "lua-sandbox", "parle", "v8js"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (INPUT, &["ast\\parse_file", "ffi::cdef", "ffi::load", "ffi::scope", "lua::include"]),
            (OUTPUT, &["luasandboxfunction::dump", "parle\\lexer::dump", "parle\\parser::dump", "parle\\rlexer::dump", "parle\\rparser::dump"]),
            (
                ENVIRONMENT,
                &[
                    "ast\\get_metadata",
                    "ast\\get_supported_versions",
                    "lua::getversion",
                    "luasandbox::getcpuusage",
                    "luasandbox::getmemoryusage",
                    "luasandbox::getpeakmemoryusage",
                    "luasandbox::getprofilerfunctionreport",
                    "luasandbox::getversioninfo",
                ],
            ),
            (SHARED_STATE, &["v8js::getextensions", "v8js::registerextension"]),
            (
                NotKnown("the script decides"),
                &[
                    "lua::__construct",
                    "lua::call",
                    "lua::eval",
                    "luasandbox::callfunction",
                    "luasandboxfunction::call",
                    "v8js::createsnapshot",
                    "v8js::executescript",
                    "v8js::executestring",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(SETTING, &["ast\\*"]), (ENVIRONMENT, &["Lua::LUA_VERSION", "V8Js::V8_VERSION"])] },
};
