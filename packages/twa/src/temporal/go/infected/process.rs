use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("os", row("Exit FindProcess StartProcess")),
    ("os/exec", row("Command CommandContext LookPath")),
    ("os/exec.Cmd", row("CombinedOutput Output Run Start Wait")),
];
