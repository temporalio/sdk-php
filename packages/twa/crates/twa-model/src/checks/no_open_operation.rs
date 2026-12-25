use super::{Check, Fact, Kind};

const FORMULA: &str = "~(IsFinished /\\ \\E id \\in DOMAIN state.operations : state.operations[id].status = \"open\" /\\ state.operations[id].kind /= \"timer\" /\\ \"gone\" \\notin DOMAIN state.operations[id] /\\ ~Runtime!IsDetached(state, id))";

pub(super) fn check() -> Check {
    Check {
        name: "StandardNoOpenOperationAtTheEnd".into(),
        formula: FORMULA.into(),
        kind: Kind::Never,
        reads: Some(Fact { sort: "operation", numbers: "OpenAtTheEnd(s)".into() }),
        watches: None,
        definition: None,
    }
}
