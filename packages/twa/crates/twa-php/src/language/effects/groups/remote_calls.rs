use super::super::class::{CLOCK, ENVIRONMENT, INPUT, PAUSE, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["grpc", "oauth", "pam", "radius", "yar", "zookeeper"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "grpc\\callcredentials::*",
                    "grpc\\channelcredentials::*",
                    "grpc\\servercredentials::*",
                    "grpc\\timeval::*",
                    "oauth_get_sbs",
                    "oauth_urlencode",
                    "yar_client_exception::*",
                    "yar_server_exception::*",
                ],
            ),
            (CLOCK, &["grpc\\timeval::now"]),
            (PAUSE, &["grpc\\timeval::sleepuntil"]),
            (RANDOM, &["oauthprovider::generatetoken"]),
            (INPUT, &["grpc\\channelcredentials::createdefault"]),
            (
                SHARED_STATE,
                &[
                    "grpc\\channelcredentials::setdefaultrootspem",
                    "zookeeper::setdebuglevel",
                    "zookeeper::setdeterministicconnorder",
                    "zookeeper::setlogstream",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["YAR_VERSION"])] },
};
