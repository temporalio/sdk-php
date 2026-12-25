use super::own;
use crate::checks::WATCH;
use twa_ir::graph::{End, Nothing, Operand, Routine, Step};

pub(super) fn watch(routine: &mut Routine<Nothing>) {
    let Some(slot) = WATCH.slot_of(routine) else { return };
    let (field, _) = WATCH.ghost;
    let change = format!("IF \"{field}\" \\in DOMAIN {{s}} THEN [{{s}} EXCEPT !.{field} = @ \\/ ({})] ELSE {{s}}", WATCH.value);
    for block in &mut routine.blocks {
        if matches!(block.end, End::Throw(_)) && block.handler.is_none() {
            block.steps.push(Step { into: None, instruction: own::compute(&own::changing(&change), vec![Operand::Slot(slot)]), line: block.line });
        }
    }
}
