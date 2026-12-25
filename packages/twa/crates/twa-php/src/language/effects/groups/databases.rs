use super::super::class::{ENVIRONMENT, INPUT, PURE, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["dba", "mysqli", "pdo", "pgsql", "sqlite3", "sqlsrv"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &["dba_key_split", "mysqli_sql_exception::getsqlstate", "pg_unescape_bytea", "sqlite3::escapestring", "sqlsrv_phptype_*", "sqlsrv_sqltype_*"],
            ),
            (
                ENVIRONMENT,
                &[
                    "confirm_pdo_ibm_compiled",
                    "dba_handlers",
                    "dba_list",
                    "mysqli::get_client_info",
                    "mysqli::thread_safe",
                    "mysqli_get_client_info",
                    "mysqli_get_client_version",
                    "mysqli_thread_safe",
                    "pdo::getavailabledrivers",
                    "pdo_drivers",
                    "sqlite3::version",
                ],
            ),
            (SHARED_STATE, &["mysqli_report", "sqlsrv_configure", "sqlsrv_errors", "sqlsrv_get_config"]),
        ],
    },
    constants: Rows {
        other: Some(PURE),
        rows: &[
            (ENVIRONMENT, &["PGSQL_LIBPQ_*"]),
            (SETTING, &["PDO::MYSQL_ATTR_*", "Pdo\\Mysql::MYSQL_ATTR_*", "Pdo\\Pgsql::MYSQL_ATTR_*", "Pdo\\Sqlite::MYSQL_ATTR_*"]),
        ],
    },
};
