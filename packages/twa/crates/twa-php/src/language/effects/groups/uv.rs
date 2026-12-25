use super::super::class::{CLOCK, ENVIRONMENT, INPUT, PURE, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["uv"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["uv_err_name", "uv_ip4_addr", "uv_ip4_name", "uv_ip6_addr", "uv_ip6_name", "uv_strerror"]),
            (CLOCK, &["uv_hrtime", "uv_now"]),
            (
                ENVIRONMENT,
                &[
                    "uv_cpu_info",
                    "uv_exepath",
                    "uv_get_free_memory",
                    "uv_get_total_memory",
                    "uv_interface_addresses",
                    "uv_loadavg",
                    "uv_resident_set_memory",
                    "uv_uptime",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(SETTING), rows: &[] },
};
