use super::waits::conditions;
use super::{Asked, Found};
use twa_ir::graph::Key;
use twa_ir::questions::erased;
use twa_ir::values::Cell;

const MESSAGE: &str = "This write erases the data of a signal or an update that arrived before the wait.";

pub fn found(asked: &Asked) -> Vec<Found> {
    if asked.others.written.is_empty() {
        return vec![];
    }
    let conditions = conditions(asked);
    let erased = asked.main.iter().flat_map(|main| erased(&asked.bound, &asked.touches, *main, &asked.others, &conditions));

    erased.map(|erased| Found::new(erased.context, erased.line, format!("{} before the wait", name(&erased.cell)), "lost message", MESSAGE)).collect()
}

fn name(cell: &Cell) -> String {
    match &cell.key {
        Some(Key::Text(name)) => format!("$this->{}", String::from_utf8_lossy(name)),
        _ => "the data".into(),
    }
}
