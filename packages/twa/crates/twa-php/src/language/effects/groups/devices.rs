use super::super::class::{ENVIRONMENT, INPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["dio", "expect", "inotify", "io_poll", "rpminfo", "svn"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["io\\poll\\backend::cases", "io\\poll\\event::cases", "rpmvercmp"]),
            (
                ENVIRONMENT,
                &[
                    "io\\poll\\backend::getavailablebackends",
                    "io\\poll\\backend::isavailable",
                    "io\\poll\\backend::supportsedgetriggering",
                    "svn::client_version",
                    "svn_client_version",
                ],
            ),
            (SHARED_STATE, &["rpmaddtag", "svn::auth_get_parameter", "svn::auth_set_parameter", "svn_auth_get_parameter", "svn_auth_set_parameter"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["RPMVERSION"]), (SETTING, &["F_*", "O_*"])] },
};
