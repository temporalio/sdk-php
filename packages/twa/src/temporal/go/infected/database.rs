use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("database/sql", row("Open OpenDB")),
    (
        "database/sql.Conn",
        row("BeginTx Exec* Ping* Prepare* Query* Raw"),
    ),
    (
        "database/sql.DB",
        row("Begin* Conn Exec* Ping* Prepare* Query*"),
    ),
    ("database/sql.Stmt", row("Exec* Query*")),
    (
        "database/sql.Tx",
        row("Commit Exec* Prepare* Query* Rollback Stmt*"),
    ),
];
