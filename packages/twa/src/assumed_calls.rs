use crate::checks::starts;
use crate::model::Outcome;
use crate::rules::Verdict;

#[derive(Default)]
pub struct AssumedCalls {
    claims: Vec<String>,
    has_catch: bool,
}

impl AssumedCalls {
    pub fn add(&mut self, claim: &str) {
        self.claims.push(claim.into());
    }

    pub fn add_catch(&mut self) {
        self.has_catch = true;
    }

    pub fn soften(&self, outcomes: &mut [Outcome]) {
        let Some(claim) = self.claims.first().filter(|_| self.has_catch) else { return };
        for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated) {
            let Some(name) = outcome.check.strip_prefix(starts::PREFIX) else { continue };
            outcome.message =
                Some(format!("No run starts {name}, but the model assumes that {claim}. An exception of this code can go to a catch that starts {name}."));
            outcome.verdict = Verdict::Undetermined;
        }
    }
}
