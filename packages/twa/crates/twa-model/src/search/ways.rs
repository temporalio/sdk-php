use super::module;
use super::run::Graph;
use super::{Answer, Search};
use crate::checks::Check;
use std::fs;
use std::io::Result;

pub const FILE: &str = "Ways.tla";
const CONFIG: &str = "Ways.cfg";
const HEAD: &str = r#"---- MODULE Ways ----
EXTENDS Search

Named(events) == [i \in DOMAIN events |-> IF events[i].event = "reply" THEN [name |-> state.operations[events[i].id].name] @@ events[i] ELSE events[i]]

Replies(name) == \E i \in DOMAIN batch' : batch'[i].event = "reply" /\ batch'[i].name = name

Gives(name, value) == \E i \in DOMAIN batch' : batch'[i].event = "reply" /\ batch'[i].name = name /\ batch'[i].ok /\ Same(batch'[i].value[batch'[i].id], value)

Chooses(place, answer) == \E i \in DOMAIN batch' : batch'[i].event = "choice" /\ batch'[i].place = place /\ batch'[i].answer = answer

"#;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Answer(String),
    Choice(String),
}

impl Way {
    fn condition(&self) -> String {
        match self {
            Self::Answer(name) => {
                format!("([]<><<Replies({name:?})>>_Steps => \\A value \\in Results({name:?}) : []<><<Gives({name:?}, value)>>_Steps)")
            }
            Self::Choice(place) => format!("([]<><<Chooses({place:?}, TRUE)>>_Steps <=> []<><<Chooses({place:?}, FALSE)>>_Steps)"),
        }
    }
}

impl Search<'_> {
    pub fn answer_with_ways<'w>(&self, check: &Check, ways: impl Iterator<Item = &'w Way>) -> Result<Answer> {
        let ways: String = ways.map(|way| format!("\n    /\\ {}", way.condition())).collect();
        let module = format!("{HEAD}Asked == (\n    /\\ TRUE{ways}\n) => ({})\n\n====\n", check.formula);
        for graph in [Graph::Full, Graph::Reduced] {
            let folder = self.folder.join(graph.name());
            fs::write(folder.join(FILE), &module)?;
            fs::write(folder.join(CONFIG), module::with_ways(graph))?;
        }

        Ok(self.search((FILE, CONFIG), self.time.seconds_of_a_search())?.1)
    }
}
