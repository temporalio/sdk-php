use super::permitted::Permitted;
use super::rows::Shape;
use crate::export::quoted;
use crate::sdk;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    pub class: &'static str,
    pub message: Option<&'static str>,
    pub timeout: Option<i64>,
    pub is_final: Option<bool>,
    pub previous: Option<Box<Self>>,
    pub need: Option<String>,
}

impl Kind {
    pub fn of(operation: sdk::Kind, permitted: Permitted) -> Self {
        let kind = match permitted.shape {
            Shape::Application(is_final) => Self::application(is_final),
            Shape::Timeout(number) => Self { class: "TimeoutFailure", message: message(operation, number), timeout: Some(number), ..Self::default() },
            Shape::Plain(class) => Self::plain(class),
        };

        Self { need: permitted.need, ..kind }
    }

    fn application(is_final: bool) -> Self {
        Self { class: "ApplicationFailure", is_final: Some(is_final), ..Self::default() }
    }

    fn plain(class: &'static str) -> Self {
        let has_cause = matches!(class, "ActivityFailure" | "ChildWorkflowFailure" | "NexusOperationFailure");

        Self { class, is_final: (class == "ServerFailure").then_some(true), previous: has_cause.then(|| Box::new(Self::application(true))), ..Self::default() }
    }

    pub fn or(&mut self, other: Self) {
        if let (Some(own), Some(need)) = (&mut self.need, other.need)
            && self.class == other.class
            && *own != need
        {
            *own = format!("{own}, or {need}");
        }
    }

    pub fn full_class(&self) -> String {
        let folder = if self.class == "HandlerException" { "Temporal\\Nexus\\Exception" } else { "Temporal\\Exception\\Failure" };

        format!("{folder}\\{}", self.class)
    }

    pub fn details(&self, asked: &BTreeSet<&'static str>) -> Vec<(&'static str, String)> {
        let details = [
            ("nonRetryable", self.is_final.map(|is_final| is_final.to_string().to_uppercase())),
            ("originalMessage", self.message.map(|message| quoted(message.as_bytes()))),
            ("timeoutType", self.timeout.map(|timeout| timeout.to_string())),
        ];

        details.into_iter().filter(|(name, _)| asked.contains(name)).filter_map(|(name, value)| Some((name, value?))).collect()
    }

    pub fn text(&self, asked: &BTreeSet<&'static str>) -> String {
        let previous = self.previous.as_ref().map_or_else(|| "Null".into(), |previous| previous.text(asked));
        let message = self.message.map_or_else(|| "Opaque".into(), |message| quoted(message.as_bytes()));
        let error = format!("Throwable(\"{}\", {message}, {previous})", self.class);
        let need = self.need.as_ref().map(|need| ("need", quoted(need.as_bytes())));
        let fields: Vec<_> = self.details(asked).into_iter().chain(need).map(|(name, value)| format!("{name} |-> {value}")).collect();

        if fields.is_empty() { error } else { format!("([{}] @@ {error})", fields.join(", ")) }
    }
}

fn message(operation: sdk::Kind, timeout: i64) -> Option<&'static str> {
    match (operation, timeout) {
        (sdk::Kind::Activity, 1) => Some("activity StartToClose timeout"),
        (sdk::Kind::Activity, 2) => Some("activity ScheduleToStart timeout"),
        (sdk::Kind::Activity, 4) => Some("activity Heartbeat timeout"),
        (sdk::Kind::LocalActivity, _) => Some("deadline exceeded"),
        (sdk::Kind::ChildWorkflow, _) => Some("Child workflow timeout"),
        (sdk::Kind::Nexus, _) => Some("operation timed out"),
        _ => None,
    }
}
