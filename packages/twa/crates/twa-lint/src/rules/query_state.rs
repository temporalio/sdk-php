use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct QueryState;

impl Rule for QueryState {
    fn definition(&self) -> Definition {
        Definition {
            code: "query-state",
            reason: "state in a query",
            message: "A replay does not run a query, so the data of the workflow is different after it. Do not change data in a query. Use a signal or an update.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.writes_outside(&facts.queries).into_iter().filter_map(|act| Found::in_zone(facts, &facts.queries, act)).collect()
    }
}
