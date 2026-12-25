use std::fmt;
use twa_ir::graph::{Line, Name};

#[derive(Clone, Debug, PartialEq)]
pub enum Missing {
    Absent(Name),
    Repeated { name: Name, places: Vec<(Name, Line)> },
    Unreadable { path: Name, line: Line, reason: Name, is_refused_by_php: bool },
    Endless(Name),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Parent,
    Interface,
    Trait,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gap {
    Class { role: Role, missing: Missing },
    Clash { method: Name, first: Name, second: Name },
}

impl fmt::Display for Missing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent(name) => write!(formatter, "absent: {name}"),
            Self::Repeated { name, places } => {
                let places: Vec<_> = places.iter().map(|(path, line)| format!("{path}:{line}")).collect();

                write!(formatter, "repeated: {name} in {}", places.join(", "))
            }
            Self::Unreadable { path, line, reason, .. } => write!(formatter, "unreadable: {path}:{line}: {reason}"),
            Self::Endless(name) => write!(formatter, "endless: {name}"),
        }
    }
}
