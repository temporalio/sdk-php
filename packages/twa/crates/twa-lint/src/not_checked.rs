use std::fmt::{Display, Formatter, Result};
use twa_ir::graph::Line;
use twa_php::index::Index;
use twa_php::index::missing::Missing;
use twa_temporal::workflow::Workflow;

const NO_START: &str = "it has the workflow attribute and no workflow method";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotChecked {
    pub class: Option<String>,
    pub file: String,
    pub line: Line,
    pub reason: String,
}

impl NotChecked {
    pub(crate) fn missing(index: &Index, class: &str, missing: &Missing) -> Self {
        let reason = sentence(missing);
        let (file, line) = match missing {
            Missing::Unreadable { path, line, .. } => (path.to_string(), *line),
            Missing::Repeated { places, .. } if !places.is_empty() => (places[0].0.to_string(), places[0].1),
            _ => place(index, class),
        };

        Self { class: Some(class.into()), file, line, reason }
    }

    pub(crate) fn stopped(index: &Index, class: &str, reason: String) -> Self {
        let (file, line) = place(index, class);

        Self { class: Some(class.into()), file, line, reason }
    }

    pub(crate) fn without_start(index: &Index, class: &str) -> Option<Self> {
        Workflow::is_without_start(index, class).then(|| Self::stopped(index, class, NO_START.into()))
    }

    pub(crate) fn unread_file(file: String, reason: String) -> Self {
        Self { class: None, file, line: 1, reason }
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

fn place(index: &Index, class: &str) -> (String, Line) {
    index.class(class).map_or_else(|_| (String::new(), 0), |class| (class.declaration.path.to_string(), class.declaration.line))
}

impl Display for NotChecked {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match &self.class {
            Some(class) => write!(formatter, "The class {class} is not checked: {}.", self.reason),
            None => write!(formatter, "The tool cannot read the file: {}.", self.reason),
        }
    }
}
