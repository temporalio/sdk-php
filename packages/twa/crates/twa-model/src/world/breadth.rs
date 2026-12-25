use super::alternatives::int;
use twa_ir::graph::Key;
use twa_php::index::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breadth {
    One,
    Pairs,
}

impl Breadth {
    pub fn integers(self) -> Vec<Value> {
        match self {
            Self::One => vec![int(0), int(1)],
            Self::Pairs => vec![int(1), int(2)],
        }
    }

    pub fn list(self) -> Value {
        Value::Array(self.elements(int).collect())
    }

    pub fn elements(self, element: fn(i64) -> Value) -> impl Iterator<Item = (Key, Value)> {
        let numbers = match self {
            Self::One => 1..=1,
            Self::Pairs => 1..=2,
        };

        (0..).zip(numbers).map(move |(key, number)| (Key::Int(key), element(number)))
    }
}
