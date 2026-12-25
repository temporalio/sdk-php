use crate::options::ModelOptions;
use indexmap::IndexSet;
use serde_json::Value;

const MAKE_IT_HOLD: &str =
    "Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\".";
pub const BOUND_ADVICE: &str = " Give a larger maxOperations.";
pub const MESSAGES_ADVICE: &str = " A larger maxMessages helps only when a fixed number of messages ends the run.";
pub const DEPENDS_ON_NO_ANSWER: &str = "The defect does not depend on the data that the model does not know.";

pub enum Failure {
    Message(String),
    CanFinish,
    Starts(String),
    Reachable(String),
    Applies(String),
    Reaches(String),
}

impl Failure {
    pub fn message(&self, rule: &str, bound: Option<usize>) -> String {
        let stopped = bound.map_or_else(String::new, |n| format!(" before the bound maxOperations = {n} stopped a run"));
        let mut message = match self {
            Self::Message(text) => return text.clone(),
            Self::CanFinish => format!("No run of the workflow finishes{stopped}."),
            Self::Starts(name) => format!("No run starts {name}{stopped}."),
            Self::Reachable(undelivered) if bound.is_none() && !undelivered.is_empty() => {
                return format!("The state of the rule {rule} is not reachable.{undelivered}");
            }
            Self::Reachable(_) => format!("The state of the rule {rule} is not reachable{stopped}."),
            Self::Applies(condition) if bound.is_none() => return format!("The condition of the rule {rule} never holds: {condition}. {MAKE_IT_HOLD}"),
            Self::Applies(_) => format!("The condition of the rule {rule} never holds{stopped}."),
            Self::Reaches(goal) if bound.is_none() => return format!("The goal of the rule {rule} never holds: {goal}. {MAKE_IT_HOLD}"),
            Self::Reaches(_) => format!("The rule {rule} does not get to its goal{stopped}."),
        };
        if bound.is_some() {
            message.push_str(BOUND_ADVICE);
        }
        message
    }
}

pub fn choice_text(choice: &Value) -> String {
    let text = |field: &str| choice[field].as_str().unwrap_or_default();

    format!("{} is {} in {}:{}", text("condition"), choice["answer"], text("file"), choice["line"])
}

pub fn possible(failure: &Failure, holds: bool, check: &str, choices: &[&Value], needs: Option<String>) -> String {
    let found = if holds { failure.message("", None) } else { format!("A run gets to the state that the check {check} looks for.") };

    let guess = (!choices.is_empty()).then(|| guessed(choices));

    std::iter::once(found).chain(guess).chain(needs).collect::<Vec<_>>().join(" ")
}

pub fn stopped(loops: &[String]) -> String {
    format!("The model does not run {}.", loops.join(" or "))
}

pub fn guessed(choices: &[&Value]) -> String {
    let different = |field: &str| -> IndexSet<&str> { choices.iter().filter_map(|choice| choice[field].as_str()).collect() };
    let advice: Vec<&str> = different("give").into_iter().collect();
    let reasons: String = different("reason").into_iter().map(|reason| format!(" {reason}.")).collect();
    let texts: Vec<String> = choices.iter().map(|choice| choice_text(choice)).collect();

    format!("The run takes a branch on data that the model does not know: {}.{reasons} Give {}.", texts.join(", "), advice.join(" and "))
}

pub fn unviolated(check: &str, bound: usize, start: &str) -> String {
    format!("The check {check} found no violation before the bound maxOperations = {bound} stopped a run.{start}{BOUND_ADVICE}")
}

pub fn unfinished(failure: &Failure, messages: usize) -> String {
    let open = match failure {
        Failure::CanFinish => format!("No run of the workflow finishes before the bound maxMessages = {messages} stopped a run."),
        _ => format!("A run is still open after the bound maxMessages = {messages} stopped the messages."),
    };

    open + MESSAGES_ADVICE
}

pub fn unproven(assumptions: &[String]) -> String {
    format!("No run raises a PHP error that the model knows. The check holds if {}.", listed(assumptions))
}

pub fn listed(items: &[String]) -> String {
    match items {
        [.., last] if items.len() > 1 => format!("{} and {last}", items[..items.len() - 1].join(", ")),
        _ => items.concat(),
    }
}

pub fn undelivered(signals: &[&str], updates: &[&str], options: &ModelOptions) -> String {
    let mut sentences = vec![];
    for (kind, names, deliveries) in [("signal", signals, &options.signals), ("update", updates, &options.updates)] {
        for name in names.iter().filter(|name| deliveries.get(**name).is_none_or(Vec::is_empty)) {
            sentences.push(format!(
                " The world permits no {kind} {name}. Give the option \"{kind}s\": {{\"{name}\": [[...]]}} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments."
            ));
        }
    }
    sentences.concat()
}
