use super::super::class::{INPUT, OUTPUT, PURE, RANDOM, TIME_ZONE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["com", "win32service"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["variant::__construct", "variant_*"]),
            (RANDOM, &["com_create_guid"]),
            (
                OUTPUT,
                &[
                    "com_print_typeinfo",
                    "win32_continue_service",
                    "win32_create_service",
                    "win32_delete_service",
                    "win32_pause_service",
                    "win32_set_service_status",
                    "win32_start_service",
                    "win32_start_service_ctrl_dispatcher",
                    "win32_stop_service",
                ],
            ),
            (TIME_ZONE, &["variant_date_from_timestamp", "variant_date_to_timestamp"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
