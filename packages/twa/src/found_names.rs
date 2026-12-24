use crate::checks::starts;
use crate::model::Outcome;
use crate::rules::Verdict;
use indexmap::IndexMap;
use std::collections::HashSet;

#[derive(Default)]
pub struct FoundOperations {
    places: IndexMap<String, String>,
    constant: HashSet<String>,
}

impl FoundOperations {
    pub fn add_constant(&mut self, name: &str) {
        self.constant.insert(name.into());
    }

    pub fn add(&mut self, name: &str, place: String) {
        self.places.entry(name.into()).or_insert(place);
    }

    pub fn soften(&self, outcomes: &mut [Outcome]) {
        for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated) {
            let Some(name) = outcome.check.strip_prefix(starts::PREFIX).filter(|name| !self.constant.contains(*name)) else { continue };
            let Some(place) = self.places.get(name) else { continue };
            outcome.message = Some(format!(
                "No run starts {name}. The code computes the name of the operation in {place}. The tool found the name {name} in the code, but it does not know that a run must take this name."
            ));
            outcome.verdict = Verdict::Undetermined;
        }
    }
}
