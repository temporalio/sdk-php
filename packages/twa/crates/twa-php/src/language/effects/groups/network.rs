use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["standard"],
    functions: Rows {
        other: None,
        rows: &[
            (PURE, &["inet_ntop", "inet_pton"]),
            (
                INPUT,
                &[
                    "checkdnsrr",
                    "dns_check_record",
                    "dns_get_mx",
                    "dns_get_record",
                    "fsockopen",
                    "get_headers",
                    "get_meta_tags",
                    "gethostbyaddr",
                    "gethostbyname",
                    "gethostbynamel",
                    "getmxrr",
                    "getprotobyname",
                    "getprotobynumber",
                    "getservbyname",
                    "getservbyport",
                    "pfsockopen",
                ],
            ),
            (OUTPUT, &["closelog", "mail", "openlog", "syslog"]),
            (ENVIRONMENT, &["net_get_interfaces"]),
        ],
    },
    constants: Rows { other: None, rows: &[(SETTING, &["LOG_*"])] },
};
