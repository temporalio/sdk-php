use super::registered::Target;
use super::{Asked, Found};

const MESSAGE: &str = "The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. Give an arrow function, for example fn (string $x) => $this->saga->onCancel($x).";

pub type Foreign<'a> = &'a dyn Fn(&Target) -> Option<String>;

pub fn found(asked: &Asked, foreign: Foreign<'_>) -> Vec<Found> {
    let found = asked.registered.0.iter().filter_map(|(spot, target)| Some((spot, foreign(target)?)));

    found.map(|(spot, construct)| Found::new(spot.context, spot.line, construct, "unbound handler", MESSAGE)).collect()
}
