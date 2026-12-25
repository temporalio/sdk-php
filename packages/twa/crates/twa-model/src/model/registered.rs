use super::Unknown;
use crate::php::Php;
use crate::table::Table;
use crate::world::{Asked, Registered};
use twa_ir::graph::{End, FunctionId};
use twa_ir::questions::Ways;
use twa_ir::values::{Bound, BoundRoutine};

const CALCULATED: &str = "a handler with a name or a function that the code calculates";
const WARNING_IS_ERROR: &str = "a warning in this handler, because the SDK changes it into a BadMethodCallException";

pub(super) fn left_out<'a>(bound: &'a Bound, asked: &'a Asked, php: &'a Php<'_>) -> impl Iterator<Item = Unknown> + 'a {
    asked.registered.iter().filter_map(move |own| {
        let routine = bound.routine(own.spot.context);

        Some(Unknown {
            file: php.file(routine.key.function).as_deref().map(Into::into),
            routine: routine.routine.name.to_string(),
            line: own.spot.line,
            kind: "Message".into(),
            reason: reason(bound, asked, own)?.into(),
        })
    })
}

fn reason(bound: &Bound, asked: &Asked, own: &Registered) -> Option<&'static str> {
    if own.closures.is_empty() || own.names.as_ref().is_some_and(Vec::is_empty) {
        return Some(CALCULATED);
    }

    own.closures.iter().any(|closure| warns_before_a_wait(bound, asked, *closure)).then_some(WARNING_IS_ERROR)
}

fn warns_before_a_wait(bound: &Bound, asked: &Asked, closure: FunctionId) -> bool {
    let is_generator = bound.routines().filter(|own| own.key.function == closure).any(has_wait);
    let ways = Ways::new(bound, &[closure], |_, _| false);
    let mut functions = ways.contexts().map(|context| bound.routine(context).key.function);

    !is_generator && functions.any(|function| asked.warned.contains(&function))
}

fn has_wait(own: &BoundRoutine) -> bool {
    own.routine.blocks.iter().any(|block| matches!(block.end, End::Suspend { .. }))
}
