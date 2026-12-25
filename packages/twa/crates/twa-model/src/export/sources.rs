use indexmap::IndexSet;
use twa_ir::graph::Line;

#[derive(Default)]
pub(super) struct Sources(IndexSet<String>);

impl Sources {
    pub fn number(&mut self, place: String) -> Line {
        Line::try_from(self.0.insert_full(place).0).expect("fewer than 2^32 places")
    }

    pub fn text(&self, number: Line) -> &str {
        &self.0[number as usize]
    }
}
