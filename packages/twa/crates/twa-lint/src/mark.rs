use std::fmt::{Display, Formatter, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Red,
    Yellow,
    Grey,
    Green,
}

impl Mark {
    pub const ALL: [Self; 4] = [Self::Red, Self::Yellow, Self::Grey, Self::Green];

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Grey => "grey",
            Self::Green => "green",
        }
    }
}

impl Display for Mark {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.pad(self.name())
    }
}
