use std::ops::{BitAnd, BitOr, BitOrAssign};
use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content, Kinds};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Types(u16);

impl Types {
    pub const NONE: Self = Self(0);
    pub const ABSENT: Self = Self(1);
    pub const NULL: Self = Self(1 << 1);
    pub const FALSE: Self = Self(1 << 2);
    pub const TRUE: Self = Self(1 << 3);
    pub const INT: Self = Self(1 << 4);
    pub const FLOAT: Self = Self(1 << 5);
    pub const TEXT: Self = Self(1 << 6);
    pub const ARRAY: Self = Self(1 << 7);
    pub const OBJECT: Self = Self(1 << 8);
    pub const CLOSURE: Self = Self(1 << 9);

    pub const BOOL: Self = Self(Self::FALSE.0 | Self::TRUE.0);
    pub const NUMBER: Self = Self(Self::INT.0 | Self::FLOAT.0);
    pub const KEY: Self = Self(Self::INT.0 | Self::TEXT.0);
    pub const SCALAR: Self = Self(Self::BOOL.0 | Self::NUMBER.0 | Self::TEXT.0);
    pub const PLAIN: Self = Self(Self::NULL.0 | Self::SCALAR.0 | Self::ARRAY.0);
    pub const NOTHING: Self = Self(Self::ABSENT.0 | Self::NULL.0);
    pub const ANY_OBJECT: Self = Self(Self::OBJECT.0 | Self::CLOSURE.0);
    pub const MIXED: Self = Self(Self::NULL.0 | Self::SCALAR.0 | Self::ARRAY.0 | Self::ANY_OBJECT.0);

    const KINDS: [(Self, Kinds); 6] = [
        (Self::INT, Kinds::INT),
        (Self::FLOAT, Kinds::FLOAT),
        (Self::TEXT, Kinds::TEXT),
        (Self::ARRAY, Kinds::ARRAY),
        (Self::OBJECT, Kinds::OBJECT),
        (Self::CLOSURE, Kinds::FUNCTION),
    ];
    const CONSTANTS: [(Self, Constant); 4] =
        [(Self::ABSENT, Constant::Absent), (Self::NULL, Constant::Null), (Self::FALSE, Constant::Bool(false)), (Self::TRUE, Constant::Bool(true))];

    pub fn named(name: &str) -> Self {
        match name {
            "int" => Self::INT,
            "bool" => Self::BOOL,
            "float" => Self::FLOAT,
            "text" => Self::TEXT,
            _ => Self::MIXED,
        }
    }

    pub fn of(content: &Content) -> Self {
        let mut types = content.atoms().iter().fold(Self::NONE, |types, atom| types | Self::of_atom(atom));
        for (own, kind) in Self::KINDS {
            if content.kinds().has(kind) {
                types |= own;
            }
        }
        if !content.classes().is_empty() {
            types |= Self::OBJECT;
        }
        if content.array().is_some() {
            types |= Self::ARRAY;
        }

        types
    }

    fn of_atom(atom: &Atom) -> Self {
        match atom {
            Atom::Constant(constant) => Self::of_constant(constant),
            Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) => Self::CLOSURE,
            Atom::Object(..) | Atom::Coroutine(_) => Self::OBJECT,
            Atom::Cell(_) => Self::MIXED,
        }
    }

    pub fn of_constant(constant: &Constant) -> Self {
        match constant {
            Constant::Absent => Self::ABSENT,
            Constant::Null => Self::NULL,
            Constant::Bool(false) => Self::FALSE,
            Constant::Bool(true) => Self::TRUE,
            Constant::Int(_) => Self::INT,
            Constant::Float(_) => Self::FLOAT,
            Constant::Text(_) => Self::TEXT,
        }
    }

    pub fn content(self) -> Content {
        let constants = Self::CONSTANTS.iter().filter(|(own, _)| self.has(*own)).map(|(_, constant)| Atom::Constant(constant.clone()));
        let mut content = Content::atoms_of(constants);
        content.join(&Content::any_of(self.kinds()), &mut vec![]);

        content
    }

    pub fn kinds(self) -> Kinds {
        Self::KINDS.iter().filter(|(own, _)| self.has(*own)).fold(Kinds::NONE, |kinds, (_, kind)| kinds | *kind)
    }

    pub fn each(self) -> impl Iterator<Item = Self> {
        (0..10).map(|bit| Self(1 << bit)).filter(move |own| self.has(*own))
    }

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn is_only(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl BitOr for Types {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Types {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl BitAnd for Types {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}
