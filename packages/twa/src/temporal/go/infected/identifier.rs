use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("uuid", row("New NewV4 NewV7")),
    (
        "github.com/google/uuid",
        row("New NewString NewRandom NewUUID NewV6 NewV7* NewDCE* GetTime"),
    ),
];
