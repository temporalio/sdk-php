use super::Reader;
use crate::api::given::{APPLICATION_FAILURE, Given};
use crate::options::ModelOptions;
use serde_json::{Value, json};

impl Reader {
    pub(super) fn explain(&self, index: usize, task: usize, options: &ModelOptions) -> String {
        let line = &self.lines[index];
        let before = &self.lines[..=index];
        if line.lost {
            let lost = before.iter().filter(|line| line.lost).count();
            if lost > options.lost_attempts {
                return format!("The number of lost attempts is {lost}, and lostAttempts is {}.", options.lost_attempts);
            }
        }
        if line.batch.len() > options.batch_size {
            return format!("The workflow task has {} events, and batchSize is {}.", line.batch.len(), options.batch_size);
        }
        let messages = before.iter().flat_map(|line| &line.batch).filter(|event| matches!(event["event"].as_str(), Some("signal" | "update"))).count();
        if messages > options.max_messages {
            return format!("The number of signals and updates is {messages}, and maxMessages is {}.", options.max_messages);
        }

        let mut batch = Vec::new();
        for (event, input) in line.batch.iter().zip(&line.inputs) {
            let kind = event["event"].as_str().unwrap();
            let id = event["id"].as_u64().unwrap_or_default();
            let text = match kind {
                "signal" | "update" => {
                    let world = if kind == "signal" { &options.signals } else { &options.updates };
                    let name = event["message"].as_object().unwrap().keys().next().unwrap();
                    let args = input.as_array().unwrap();
                    if !world.get(name).is_some_and(|variants| variants.contains(args)) {
                        return format!("The {kind} {name} with the arguments {input} is not in the world.");
                    }
                    format!("the {kind} {name}({})", args.iter().map(Value::to_string).collect::<Vec<_>>().join(", "))
                }
                "cancel" if !options.cancellable => return "The run gets a cancellation request, and the world is not cancellable.".into(),
                "cancel" => "the cancellation request".into(),
                "reply" | "lost" => match self.names.get(&id) {
                    Some(name) if line.lost => format!("the lost attempt of {name}"),
                    Some(name) if event["ok"] == true => {
                        if options.results.get(name).is_some_and(|results| !results.contains(input)) {
                            return format!("The operation {name} returns {input}, and the world does not list this result.");
                        }
                        format!("the result {input} of {name}")
                    }
                    Some(name) => {
                        let error = &event["error"][id.to_string()]["previous"];
                        let class = error["class"].as_str().unwrap_or_default();
                        let message = error["message"].as_str().unwrap_or_default();
                        let is_listed = |test: &dyn Fn(&Given) -> bool| options.failures.get(name).is_some_and(|failures| failures.iter().any(test));
                        if class != APPLICATION_FAILURE && !is_listed(&|given| given.names(class)) {
                            return format!("The operation {name} fails with {class}, and the world does not list this failure.");
                        }
                        if !is_listed(&|given| given.names(class) && given.has_message(class, message)) {
                            return format!("The operation {name} fails with {}, and the world does not list this failure.", json!(message));
                        }
                        format!("the failure {} of {name}", json!(message))
                    }
                    None => match self.operations.values().find(|(operation, _)| *operation == id).map(|(_, source)| source.as_str()) {
                        Some("TimerStarted") => "the timer".into(),
                        Some("SignalExternalWorkflowExecutionInitiated") => "the external signal".into(),
                        None => "the child workflow start".into(),
                        _ => format!("the reply to operation {id}"),
                    },
                },
                _ => format!("the {kind}"),
            };
            batch.push(text);
        }
        format!("The model does not allow the workflow task {task} with: {}.", batch.join(", "))
    }
}
