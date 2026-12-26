use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[(
    "os",
    row(
        "Stdin Chmod Chown Chtimes CopyFS Create* Lchown Link Lstat Mkdir* Open* Pipe ReadDir \
             ReadFile Readlink Remove* Rename Stat Symlink Truncate WriteFile",
    ),
)];
