use super::super::class::{INPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["ftp", "ldap", "snmp", "snmp_enums"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (PURE, &["ldap_8859_to_t61", "ldap_dn2ufn", "ldap_err2str", "ldap_escape", "ldap_explode_dn", "ldap_t61_to_8859", "snmp\\*"]),
            (SHARED_STATE, &["snmp_get_quick_print", "snmp_get_valueretrieval", "snmp_set_*"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
