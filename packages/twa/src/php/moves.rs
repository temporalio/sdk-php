#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Elements {
    All,
    AllButTheFirst,
    AllButTheLast,
    Reversed,
    Joined,
    Keys,
}

const MOVES: [(&str, Elements); 6] = [
    ("array_values", Elements::All),
    ("array_shift", Elements::AllButTheFirst),
    ("array_pop", Elements::AllButTheLast),
    ("array_reverse", Elements::Reversed),
    ("array_merge", Elements::Joined),
    ("array_keys", Elements::Keys),
];

impl Elements {
    pub fn changes_the_argument(self) -> bool {
        matches!(self, Self::AllButTheFirst | Self::AllButTheLast)
    }

    pub fn operator(self) -> &'static str {
        match self {
            Self::All => "ArrayValues",
            Self::AllButTheFirst => "ShiftedArray",
            Self::AllButTheLast => "Popped",
            Self::Reversed => "ReversedArray",
            Self::Joined => "Merged",
            Self::Keys => "ArrayKeys",
        }
    }
}

pub(super) fn elements(name: &str) -> Option<Elements> {
    MOVES.iter().find(|(other, _)| *other == name).map(|(_, elements)| *elements)
}
