use crate::workflow::Workflow;
use std::fmt::{Display, Formatter, Result};
use twa_ir::graph::{Line, Name};
use twa_php::index::Index;
use twa_php::index::missing::Missing;

const NO_START: &str = "it has the workflow attribute and no workflow method";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotChecked {
    pub class: String,
    pub file: Name,
    pub line: Line,
    pub reason: String,
}

impl NotChecked {
    pub(super) fn missing(index: &Index, class: &str, missing: Missing) -> Self {
        let (file, line, reason) = match missing {
            Missing::Unreadable { path, line, reason, .. } => (path, line, reason.to_string()),
            Missing::Repeated { ref places, .. } if !places.is_empty() => (places[0].0.clone(), places[0].1, sentence(&missing)),
            missing => {
                let (file, line) = place(index, class);

                (file, line, sentence(&missing))
            }
        };

        Self { class: class.into(), file, line, reason }
    }

    pub fn new(index: &Index, class: &str, reason: String) -> Self {
        let (file, line) = place(index, class);

        Self { class: class.into(), file, line, reason }
    }

    pub(super) fn without_start(index: &Index, class: &str) -> Option<Self> {
        Workflow::is_without_start(index, class).then(|| Self::new(index, class, NO_START.into()))
    }
}

fn sentence(missing: &Missing) -> String {
    match missing {
        Missing::Absent(name) => format!("the class {name} does not exist"),
        Missing::Repeated { name, places } => {
            let places: Vec<_> = places.iter().map(|(path, _)| path.to_string()).collect();

            format!("{name} is declared in {}", places.join(" and in "))
        }
        Missing::Endless(name) => format!("{name} is a parent of itself"),
        Missing::Unreadable { reason, .. } => reason.to_string(),
    }
}

fn place(index: &Index, class: &str) -> (Name, Line) {
    index.class(class).map_or_else(|_| ("".into(), 0), |class| (class.declaration.path.clone(), class.declaration.line))
}

impl Display for NotChecked {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        let Self { class, file, line, reason } = self;

        write!(formatter, "{file}:{line}: the class {class} is not checked: {reason}")
    }
}
