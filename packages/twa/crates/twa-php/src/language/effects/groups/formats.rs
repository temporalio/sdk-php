use super::super::class::{Class::NotKnown, INPUT, OUTPUT, PURE, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["igbinary", "jsonpath", "msgpack", "simdjson", "xmlrpc", "xxtea", "yaml"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (SETTING, &["yaml_emit", "yaml_parse"]),
            (INPUT, &["yaml_parse_file", "yaml_parse_url"]),
            (OUTPUT, &["yaml_emit_file"]),
            (
                NotKnown("the classes in the text decide which code runs"),
                &[
                    "igbinary_unserialize",
                    "messagepack::unpack",
                    "messagepackunpacker::data",
                    "messagepackunpacker::execute",
                    "msgpack_unpack",
                    "msgpack_unserialize",
                ],
            ),
            (NotKnown("the registered function runs"), &["xmlrpc_server_call_method"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
