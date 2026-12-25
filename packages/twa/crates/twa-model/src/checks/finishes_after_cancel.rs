use super::{Check, Kind};

pub const NAME: &str = "StandardFinishesAfterCancel";
const LOSES_COMPLETION: &str = "<>Runtime!LosesCompletion(state)";
const FORMULA: &str = "state.cancelRequested ~> (IsFinished \\/ Cut(state))";

pub(super) fn check() -> Check {
    Check { name: NAME.into(), formula: FORMULA.into(), kind: Kind::Ends, reads: None, watches: None, definition: None }
}

impl Check {
    pub fn unless_the_sdk_loses_the_completion(&self) -> Option<Self> {
        (self.kind == Kind::Ends && self.name.ends_with(NAME)).then(|| Self { formula: format!("{LOSES_COMPLETION} \\/ ({})", self.formula), ..self.clone() })
    }
}
