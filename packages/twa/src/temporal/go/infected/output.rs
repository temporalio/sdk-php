use crate::temporal::infected::{Row, row};

const OF_A_LOGGER: Row = row("Debug* Error* Info* Log LogAttrs Warn*");

pub const ROWS: &[(&str, Row)] = &[
    ("os", row("Stderr Stdout")),
    ("log", row("Fatal* Output Panic* Print*")),
    ("log.Logger", row("Fatal* Output Panic* Print*")),
    ("log/slog", OF_A_LOGGER),
    ("log/slog.Logger", OF_A_LOGGER),
];
