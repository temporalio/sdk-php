use super::{Check, Kind};

const FORMULA: &str = "~IsFinished";

pub(super) fn check() -> Check {
    Check { name: "StandardCanFinish".into(), formula: FORMULA.into(), kind: Kind::Reaches, reads: None, watches: None, definition: None }
}
