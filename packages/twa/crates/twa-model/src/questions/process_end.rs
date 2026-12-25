use super::{Asked, Found};

const MESSAGE: &str = "It stops the PHP process of the worker, so the workflow task fails each time and the workflow does not go on. Throw an ApplicationFailure to fail the workflow, or return to finish it.";

pub fn found(asked: &Asked) -> Vec<Found> {
    asked.exits.found.iter().map(|(context, line)| Found::new(*context, *line, "exit".into(), "end of the process", MESSAGE)).collect()
}
