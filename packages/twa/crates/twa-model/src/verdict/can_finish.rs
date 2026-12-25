use super::outcome::{Outcome, Verdict};

const FINISHES: &str = "StandardFinishes";
const CAN_FINISH: &str = "StandardCanFinish";

pub fn holds_when_each_run_ends(outcomes: &mut [Outcome]) {
    if !outcomes.iter().any(|outcome| outcome.is(FINISHES, Verdict::Holds)) {
        return;
    }
    for outcome in outcomes.iter_mut().filter(|outcome| outcome.is(CAN_FINISH, Verdict::Possible)) {
        *outcome = Outcome::new(CAN_FINISH, Verdict::Holds, vec![]);
    }
}
