use super::{Check, Fact, Kind};
use crate::export::quoted;

pub(super) fn checks<'n>(operations: impl IntoIterator<Item = &'n String>) -> impl Iterator<Item = Check> {
    (1..).zip(operations).map(|(number, operation)| Check {
        name: format!("StandardStarts_{operation}"),
        formula: format!("~\\E id \\in DOMAIN state.operations : state.operations[id].name = {}", quoted(operation.as_bytes())),
        kind: Kind::Reaches,
        reads: Some(Fact { sort: "operation", numbers: format!("StartsOfThisTask(s, {{{}}})", quoted(operation.as_bytes())) }),
        watches: None,
        definition: Some(format!("StandardStarts{number}")),
    })
}
