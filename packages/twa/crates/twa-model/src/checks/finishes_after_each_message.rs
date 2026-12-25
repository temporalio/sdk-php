use super::{Check, Ghost, Kind};

const FORMULA: &str = "([]<>~CanDeliver \\/ []<><<HasDelivered>>_Steps) => <>IsFinished";
const ARRIVED: Ghost = ("arrived", "{}");

pub fn check() -> Check {
    Check { name: "FinishesAfterEachMessage".into(), formula: FORMULA.into(), kind: Kind::Ends, reads: None, watches: Some(ARRIVED), definition: None }
}
