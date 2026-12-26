use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("crypto/rand", row("Reader")),
    (
        "hash/maphash",
        row("Bytes Comparable String WriteComparable"),
    ),
    ("math/rand", row("globalRand")),
    ("math/rand/v2", row("globalRand")),
];
