use crate::graph::{Colour, FunctionId, Graph, Step, path, spread};
use crate::php::Project;

pub fn report(project: &Project, infected: &[FunctionId]) -> String {
    let graph = &project.graph;
    let marks = spread(graph, infected);
    let mut text = String::new();
    let (mut red, mut grey, mut green) = (0, 0, 0);
    for function in &project.own {
        match marks.colour(*function) {
            Colour::Red => {
                red += 1;
                text += &format!("{}\n", graph.function(*function).name);
                for step in path(graph, &marks, *function) {
                    text += &format!("    {}\n", line(graph, step));
                }
                text += "\n";
            }
            Colour::Grey => grey += 1,
            Colour::Green => green += 1,
        }
    }
    text + &format!("{red} red, {grey} grey, {green} green\n")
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
