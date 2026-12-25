use super::super::class::{ENVIRONMENT, INPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["curl", "soap", "sockets"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "curl_escape",
                    "curl_file_create",
                    "curl_multi_strerror",
                    "curl_share_strerror",
                    "curl_strerror",
                    "curl_unescape",
                    "curlfile::*",
                    "curlstringfile::*",
                    "is_soap_fault",
                    "soap\\*",
                    "soapfault::*",
                    "soapheader::*",
                    "soapparam::*",
                    "soapvar::*",
                    "socket_cmsg_space",
                ],
            ),
            (SETTING, &["socket_strerror"]),
            (ENVIRONMENT, &["curl_version"]),
            (SHARED_STATE, &["use_soap_error_handler"]),
        ],
    },
    constants: Rows {
        other: Some(PURE),
        rows: &[
            (ENVIRONMENT, &["CURLINFO_LASTONE", "CURLVERSION_NOW"]),
            (
                SETTING,
                &[
                    "AF_*",
                    "AI_*",
                    "CURLAUTH_ANY",
                    "CURLAUTH_ANYSAFE",
                    "CURLPROTO_ALL",
                    "CURLSSH_AUTH_ANY",
                    "CURLSSH_AUTH_DEFAULT",
                    "EAI_*",
                    "IPV6_*",
                    "IP_*",
                    "MCAST_*",
                    "MSG_*",
                    "SCM_*",
                    "SKF_*",
                    "SOCKET_*",
                    "SOCK_*",
                    "SOL_*",
                    "SOMAXCONN",
                    "SO_*",
                    "TCP_*",
                    "UDP_*",
                ],
            ),
        ],
    },
};
