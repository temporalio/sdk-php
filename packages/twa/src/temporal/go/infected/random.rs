use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("crypto/rand", row("Reader")),
    ("math/rand", row("globalRand")),
    ("math/rand/v2", row("globalRand")),
];
