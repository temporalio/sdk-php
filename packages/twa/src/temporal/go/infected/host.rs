use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("net", row("Interface*")),
    (
        "os",
        row("Args Environ Executable ExpandEnv Get* Hostname LookupEnv TempDir User*"),
    ),
    ("os/user", row("Current Lookup*")),
    (
        "runtime",
        row("GOMAXPROCS NumCPU NumGoroutine ReadMemStats"),
    ),
    ("time.Time", row("Local")),
];
