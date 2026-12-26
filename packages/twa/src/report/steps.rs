use crate::check::Check;
use crate::graph::{Called, FunctionId, Graph, Step};
use crate::temporal::infected::{self, Kind};

#[derive(PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub called: String,
    pub is_own: bool,
}

pub fn rows(check: &Check, steps: &[Step]) -> Vec<Row> {
    steps.iter().map(|step| row(check, step)).collect()
}

fn row(check: &Check, step: &Step) -> Row {
    let project = check.project;
    let kind = match step.called {
        Called::Function { function, .. } => kind_of(check, function),
        Called::NotKnown(_) => None,
    };
    let verb = match kind {
        Some(Kind::StaticState) => "reads",
        _ => "calls",
    };
    let called = called(&project.graph, step) + &kind_in_brackets(kind);
    Row {
        text: format!("{} {verb} {called}", start(&project.graph, step)),
        called,
        is_own: project.is_own(project.graph.call(step.call).caller),
    }
}

pub fn kind_in_brackets(kind: Option<Kind>) -> String {
    kind.map_or(String::new(), |kind| format!(" ({})", kind.name()))
}

pub fn kind_of(check: &Check, function: FunctionId) -> Option<Kind> {
    let is_infected = check.infected.contains(&function);
    let kind = is_infected.then(|| infected::kind_of(check.project, function));
    kind.flatten()
}

fn start(graph: &Graph, step: &Step) -> String {
    let call = graph.call(step.call);
    let caller = graph.function(call.caller);
    match &caller.place {
        Some(place) => format!("{}:{}", place.file, call.line),
        None => caller.name.clone(),
    }
}

fn called(graph: &Graph, step: &Step) -> String {
    let name = &graph.call(step.call).name;
    match step.called {
        Called::Function { function, choices } => {
            let name = &graph.function(function).name;
            if choices > 1 {
                format!("{name}, 1 of {choices}")
            } else {
                name.clone()
            }
        }
        Called::NotKnown(reason) if name.is_empty() => format!("a function: {reason}"),
        Called::NotKnown(reason) => format!("{name}: {reason}"),
    }
}
