use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["enchant", "geoip", "gettext", "pspell"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["geoip_region_name_by_code", "geoip_time_zone_by_country_and_region", "pspell_config_*"]),
            (OUTPUT, &["pspell_save_wordlist"]),
            (ENVIRONMENT, &["_", "dcgettext", "dcngettext", "dgettext", "dngettext", "gettext", "ngettext"]),
            (SHARED_STATE, &["bind_textdomain_codeset", "bindtextdomain", "geoip_setup_custom_directory", "textdomain"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["LIBENCHANT_VERSION"])] },
};
