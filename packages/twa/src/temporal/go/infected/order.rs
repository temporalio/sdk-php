use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    (
        "encoding/json/v2",
        row("Marshal MarshalEncode MarshalWrite"),
    ),
    ("reflect.Value", row("MapKeys MapRange")),
    ("sync.Map", row("Range")),
];
