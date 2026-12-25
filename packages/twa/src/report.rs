use crate::graph::{Colour, FunctionId, Graph, Step, path, spread};
use crate::php::Project;

pub fn report(project: &Project, infected: &[FunctionId]) -> String {
    let graph = &project.graph;
    let spread = spread(graph, infected);
    let mut text = String::new();
    let (mut red, mut possible, mut not_known, mut green) = (0, 0, 0, 0);
    for function in &project.own {
        match spread.colour(*function) {
            Colour::Red => {
                red += 1;
                text += &format!("{}\n", graph.function(*function).name);
                for step in path(graph, &spread.proven, *function) {
                    text += &format!("    {}\n", line(graph, step));
                }
                text += "\n";
            }
            Colour::PossiblyRed => possible += 1,
            Colour::NotKnown => not_known += 1,
            Colour::Green => green += 1,
        }
    }
    let grey = possible + not_known;
    text + &format!(
        "{red} red, {grey} grey ({possible} possible red target, {not_known} target not known), {green} green\n"
    )
}

fn line(graph: &Graph, step: Step) -> String {
    let call = graph.call(step.call);
    let caller = graph.function(call.caller);
    let place = match &caller.place {
        Some(place) => format!("{}:{}", place.file, call.line),
        None => caller.name.clone(),
    };
    let choice = if step.choices > 1 {
        format!(", 1 of {}", step.choices)
    } else {
        String::new()
    };
    format!(
        "{place} calls {}{choice}",
        graph.function(step.function).name
    )
}
