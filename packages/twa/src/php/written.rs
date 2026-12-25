use super::site::Given;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Date {
    Absolute,
    Relative,
    NotKnown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Absent,
    Given,
    NotKnown,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Written {
    given: u32,
    unpacked: u32,
    pub date: Option<Date>,
}

impl Written {
    pub fn add(&mut self, position: usize) {
        self.given |= bit(position);
    }

    pub fn unpack_from(&mut self, position: usize) {
        self.unpacked |= !(bit(position).wrapping_sub(1));
    }

    pub fn state(&self, position: usize) -> State {
        if self.given & bit(position) != 0 {
            State::Given
        } else if self.unpacked & bit(position) != 0 {
            State::NotKnown
        } else {
            State::Absent
        }
    }
}

fn bit(position: usize) -> u32 {
    1u32.checked_shl(position as u32).unwrap_or(0)
}

#[derive(Default)]
pub struct Arguments {
    pub given: Vec<Given>,
    pub written: Written,
}

impl From<Vec<Given>> for Arguments {
    fn from(given: Vec<Given>) -> Self {
        Self {
            given,
            written: Written::default(),
        }
    }
}
