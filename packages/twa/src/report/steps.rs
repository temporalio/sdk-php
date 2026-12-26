use crate::check::Check;
use crate::graph::{Called, FunctionId, Graph, Step};
use crate::kind::Kind;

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
    let program = check.program;
    let infection = match step.called {
        Called::Function { function, .. } => program.infected.get(&function),
        Called::NotKnown(_) => None,
    };
    let verb = infection.map_or("calls", |infection| infection.verb);
    let kind = infection.map(|infection| infection.kind);
    let called = called(&program.graph, step) + &kind_in_brackets(kind);
    Row {
        text: format!("{} {verb} {called}", start(&program.graph, step)),
        called,
        is_own: program.is_own(program.graph.call(step.call).caller),
    }
}

pub fn kind_in_brackets(kind: Option<Kind>) -> String {
    kind.map_or(String::new(), |kind| format!(" ({})", kind.name()))
}

pub fn kind_of(check: &Check, function: FunctionId) -> Option<Kind> {
    let infection = check.program.infected.get(&function);
    infection.map(|infection| infection.kind)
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
