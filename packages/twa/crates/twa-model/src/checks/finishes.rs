use super::{Check, Kind};

const FORMULA: &str = "([]<>~CanDeliver \\/ []<><<HasDelivered>>_Steps) => (<>(IsFinished \\/ Cut(state)) \\/ <>[]WaitsForAMessage)";

pub(super) fn check() -> Check {
    Check { name: "StandardFinishes".into(), formula: FORMULA.into(), kind: Kind::Ends, reads: None, watches: None, definition: None }
}
