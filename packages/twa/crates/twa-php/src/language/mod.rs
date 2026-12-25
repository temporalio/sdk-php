mod classes;
mod containers;
mod effects;
mod elements;
mod functions;
mod identity;
mod key;
mod last_error;
mod libraries;
mod loops;
pub(crate) mod number;
mod operators;
mod outcome;
mod settings;
mod truth;
mod types;
mod walks;
mod zone;

pub use classes::{is_a, is_known as is_known_class, original, subclasses};
pub use containers::changes_object;
pub use effects::{Class, FAMILY, GROUPS, Group, Rows, constant_class, constant_read, constants, function_class, functions as function_names};
pub use elements::exact_count;
pub use functions::{Function, Parameter, all, function, function_of, method, orphans};
pub use identity::{Identity, is_an_identity};
pub use key::key;
pub use last_error::{LAST_ERRORS, LastError};
pub use loops::Loop;
pub use operators::{Mode, Operator};
pub use outcome::Raises;
pub use settings::Setting;
pub use types::Types;
pub use walks::drops_results;
pub use zone::{DateUse, can_be_a_date, gives_a_moment, is_a_mutable_date};

use crate::versions::Versions;
use twa_ir::effect::{Effect, Outcome, Writes};
use twa_ir::graph::Row;
use twa_ir::value::Content;

pub fn effect(row: &Row, operands: &[Content], versions: Versions) -> Effect {
    let effect = own_effect(row, operands, versions);
    let is_lost = !row.meaning.is_copy() && is_open_result(&effect.result) && operands.iter().any(elements::has_handles);

    if is_lost { Effect { writes: Writes::Given, ..effect } } else { effect }
}

fn is_open_result(result: &Outcome) -> bool {
    match result {
        Outcome::Value(content) | Outcome::Later { value: content, .. } => elements::is_open_inside(content),
    }
}

fn own_effect(row: &Row, operands: &[Content], versions: Versions) -> Effect {
    if let Some(operator) = Operator::of(row) {
        return operator.effect(operands);
    }
    if let Some(mode) = Mode::of(row) {
        return mode.effect(operands);
    }

    functions::function_of(row).map_or_else(|| Effect::unknown(Types::MIXED.content()), |(function, written)| function.effect(written, operands, versions))
}
