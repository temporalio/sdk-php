use super::rule::Rule;

pub(super) const NETWORK: &str = "network";

pub(super) const RULE: Rule = Rule {
    reason: NETWORK,
    families: &["curl_", "socket_", "stream_socket_", "dns_", "gethostby"],
    functions: &[
        "fsockopen",
        "pfsockopen",
        "checkdnsrr",
        "getmxrr",
        "gethostbyaddr",
        "mail",
        "mb_send_mail",
        "get_headers",
        "getprotobyname",
        "getprotobynumber",
        "getservbyname",
        "getservbyport",
        "header",
        "headers_list",
        "headers_sent",
        "header_remove",
        "setcookie",
        "setrawcookie",
    ],
    ..Rule::NONE
};
