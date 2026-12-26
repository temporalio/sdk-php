use super::filled::Filled;
use super::site::Given;

const POSITIONS: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Content {
    #[default]
    Absent,
    Unpacked,
    Literal {
        is_absolute: bool,
        is_complete: bool,
    },
    Text,
    Date,
    Number,
    NoDate,
    Any,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Written([Content; POSITIONS]);

impl Written {
    pub fn add(&mut self, position: usize, content: Content) {
        if let Some(place) = self.0.get_mut(position) {
            *place = content;
        }
    }

    pub fn unpack_from(&mut self, position: usize) {
        for place in self.0.iter_mut().skip(position) {
            *place = Content::Unpacked;
        }
    }

    pub fn content(&self, position: usize) -> Content {
        self.0[position]
    }
}

#[derive(Default)]
pub struct Arguments {
    pub given: Vec<Given>,
    pub written: Written,
    pub filled: Filled,
}

impl From<Vec<Given>> for Arguments {
    fn from(given: Vec<Given>) -> Self {
        Self {
            filled: Filled::positions(given.len()),
            given,
            written: Written::default(),
        }
    }
}
