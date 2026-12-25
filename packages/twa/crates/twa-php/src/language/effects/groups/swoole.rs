use super::super::class::{Class::NotKnown, ENVIRONMENT, INPUT, PAUSE, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["swoole"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "swoole\\exitexception::*",
                    "swoole\\redis\\server::format",
                    "swoole\\websocket\\frame::*",
                    "swoole\\websocket\\server::pack",
                    "swoole\\websocket\\server::unpack",
                    "swoole_hashcode",
                    "swoole_substr_json_decode",
                ],
            ),
            (SETTING, &["swoole_strerror"]),
            (PAUSE, &["swoole\\coroutine::sleep", "swoole\\coroutine\\system::sleep"]),
            (ENVIRONMENT, &["swoole_cpu_num", "swoole_get_local_ip", "swoole_get_local_mac", "swoole_get_vm_status", "swoole_version"]),
            (
                SHARED_STATE,
                &[
                    "swoole\\atomic::*",
                    "swoole\\atomic\\long::*",
                    "swoole\\lock::*",
                    "swoole\\runtime::*",
                    "swoole\\table::*",
                    "swoole\\thread::*",
                    "swoole\\thread\\*",
                    "swoole_get_mime_type",
                    "swoole_mime_type_*",
                ],
            ),
            (NotKnown("the classes in the text decide which code runs"), &["swoole_substr_unserialize"]),
        ],
    },
    constants: Rows {
        other: Some(PURE),
        rows: &[(
            ENVIRONMENT,
            &[
                "SWOOLE_DEBUG",
                "SWOOLE_EXTRA_VERSION",
                "SWOOLE_HAVE_*",
                "SWOOLE_IOV_MAX",
                "SWOOLE_MAJOR_VERSION",
                "SWOOLE_MINOR_VERSION",
                "SWOOLE_RELEASE_VERSION",
                "SWOOLE_USE_HTTP2",
                "SWOOLE_USE_SHORTNAME",
                "SWOOLE_VERSION",
                "SWOOLE_VERSION_ID",
            ],
        )],
    },
};
