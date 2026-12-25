use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};
use twa_ir::graph::Key;
use twa_ir::questions::erased;
use twa_ir::values::Cell;

pub struct LostMessage;

impl Rule for LostMessage {
    fn definition(&self) -> Definition {
        Definition {
            code: "lost-message",
            reason: "lost message",
            message: "This write erases the data of a signal or an update that arrived before the wait.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        if facts.others.written.is_empty() {
            return vec![];
        }
        let conditions = facts.conditions();
        let erased = facts.main.iter().flat_map(|main| erased(&facts.bound, &facts.touches, *main, &facts.others, &conditions));

        erased.map(|erased| Found::in_code(erased.context, erased.line, format!("{} before the wait", name(&erased.cell)))).collect()
    }
}

fn name(cell: &Cell) -> String {
    match &cell.key {
        Some(Key::Text(name)) => format!("$this->{}", String::from_utf8_lossy(name)),
        _ => "the data".into(),
    }
}
