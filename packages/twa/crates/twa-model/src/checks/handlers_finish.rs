use super::{Check, Fact, Kind};

const FORMULA: &str = "~(IsFinished /\\ HandlersAreInterrupted(state))";

pub(super) fn check() -> Check {
    Check {
        name: "StandardHandlersFinishAtTheEnd".into(),
        formula: FORMULA.into(),
        kind: Kind::Never,
        reads: Some(Fact { sort: "scope", numbers: "HandlersAtTheEnd(s)".into() }),
        watches: None,
        definition: None,
    }
}
