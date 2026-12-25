use crate::model::LibraryCall;
use crate::options::Standard;
use crate::{Arguments, Error, ModelOptions, Outcome, Project, Step, Verdict, model, rules};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub(crate) const NOT_RUN: &str = "The model did not run these library calls";
const ONE_EVENT: &str = " with one event in a batch";
const FINISHED: [&str; 5] = ["completed", "failed", "cancelled", "continued", "stuck"];

impl Outcome {
    pub fn start_arguments(&self, project: &Project, class: &str, options: &ModelOptions) -> Result<Arguments, Error> {
        model::workflow_arguments(project, class, options)
    }
}

pub fn report(class: &str, options: &ModelOptions, outcomes: &[Outcome]) -> String {
    let mut output = String::new();
    let mut line = |text: String| {
        output.push_str(&escaped(&text));
        output.push('\n');
    };
    line(class.into());
    let mut counts = [0; 6];
    for outcome in outcomes {
        let (index, verdict) = match outcome.verdict {
            Verdict::Holds => (0, "holds"),
            Verdict::Violated => (1, "violated"),
            Verdict::Undetermined => (2, "undetermined"),
            Verdict::Vacuous => (3, "vacuous"),
            Verdict::Error => (4, "error"),
            Verdict::Possible => (5, "possible"),
        };
        counts[index] += 1;
        for text in block(outcome, verdict, options) {
            line(text);
        }
    }
    let assumptions = outcomes.first().map_or(&[][..], |outcome| outcome.assumptions.as_slice());
    if !assumptions.is_empty() {
        line(String::new());
        line("Assumptions:".into());
        for assumption in assumptions {
            line(format!("  {assumption}"));
        }
    }
    let library_calls = outcomes.first().map_or(&[][..], |outcome| outcome.library_calls.as_slice());
    if !library_calls.is_empty() {
        line(String::new());
        line(format!("{NOT_RUN}. It assumes that they send no command, change no workflow state and raise no PHP error:"));
        for LibraryCall { call, file, line: number } in library_calls {
            line(format!("  {call} in {file}:{number}"));
        }
    }
    let [hold, violated, undetermined, vacuous, errors, possible] = counts;
    format!(
        "{output}\n{} checks: {hold} hold, {violated} violated, {undetermined} undetermined, {vacuous} vacuous, {errors} errors{}",
        outcomes.len(),
        possible_count(possible)
    )
}

pub(crate) fn not_holding(outcomes: &[Outcome], options: &ModelOptions) -> Vec<String> {
    let mut lines = vec![];
    for outcome in outcomes.iter().filter(|outcome| outcome.verdict != Verdict::Holds || outcome.message.is_some()) {
        lines.extend(block(outcome, &verdict(outcome), options));
    }
    let holds = outcomes.iter().filter(|outcome| outcome.verdict == Verdict::Holds).count();
    lines.push(format!("  {holds} checks hold{}", if options.batch_size == 1 { ONE_EVENT } else { "" }));
    lines
}

pub(crate) fn verdict(outcome: &Outcome) -> String {
    serde_json::to_value(outcome.verdict).ok().and_then(|value| value.as_str().map(String::from)).unwrap_or_default()
}

pub(crate) fn escaped(text: &str) -> String {
    let mut output = String::new();
    for c in text.chars() {
        match c {
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\x08' => output.push_str("\\b"),
            '\x0c' => output.push_str("\\f"),
            _ if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => output.push_str(&format!("\\u{:04x}", c as u32)),
            _ => output.push(c),
        }
    }
    output
}

pub(crate) fn block(outcome: &Outcome, verdict: &str, options: &ModelOptions) -> Vec<String> {
    let case = case(outcome, options);
    let suffix = outcome.message.as_ref().map_or(String::new(), |message| format!(": {message}"));
    let mut lines = vec![format!("  {verdict:<14}{}{suffix}", outcome.check)];
    if let Some(unreached) = &outcome.unreached {
        let part = match outcome.verdict {
            Verdict::Undetermined => "Within the bounds of this run, this part of the rule never becomes true",
            _ => "This part of the rule never becomes true",
        };
        lines.push(format!("      {part}: {unreached}"));
    }
    if !outcome.values.is_empty() {
        lines.push(format!("      In the last state of the trace: {}", outcome.values.join(", ")));
    }
    let mut operations = HashMap::new();
    for (i, step) in outcome.trace.iter().enumerate() {
        lines.extend(step_lines(options, &mut operations, i + 1, step));
    }
    if let Some(start) = outcome.r#loop {
        lines.push(stays(outcome, start, &case));
    }
    lines
}

pub(crate) fn step_lines(options: &ModelOptions, operations: &mut HashMap<u64, Value>, number: usize, step: &Step) -> Vec<String> {
    let args = |items: &Value| items.as_array().into_iter().flatten().map(Value::to_string).collect::<Vec<_>>().join(", ");
    let mut lines = vec![];
    let mut events = vec![];
    for event in step.events.as_array().into_iter().flatten() {
        let kind = event["event"].as_str().unwrap_or_default();
        let id = event["id"].as_u64().unwrap_or_default();
        let operation = operations.get(&id).cloned().unwrap_or_default();
        let name = operation["name"].as_str().unwrap_or("operation");
        events.push(match kind {
            "start" => {
                let (_, list) = match event["arguments"].as_array() {
                    Some(values) => (None, values.as_slice()),
                    None => options.arguments.tuples().into_iter().find(|(key, _)| *key == event["arguments"].as_str()).unwrap_or_default(),
                };
                let versions = if event["old"] == true { " with the minimum version of each getVersion() call" } else { "" };
                format!("start({}){versions}", list.iter().map(Value::to_string).collect::<Vec<_>>().join(", "))
            }
            "signal" | "update" => {
                let (name, arguments) = event["message"].as_object().unwrap().iter().next().unwrap();
                format!("{kind} {name}({})", args(arguments))
            }
            "cancel" => "a cancel request".into(),
            "choice" => rules::choice_text(event),
            "lost" => format!("a lost attempt of {name}"),
            "reply" if event["ok"] == false => format!("the failure {} of {name}", json!(message(&event["error"]))),
            "reply" if operation["command"] == "NewTimer" => format!("timer {id} fires"),
            "reply" if operation["command"] == "GetNexusOperationStarted" => {
                let started = operation["start"].as_u64().and_then(|id| operations.get(&id));
                format!("{} starts", started.and_then(|item| item["name"].as_str()).unwrap_or("the Nexus operation"))
            }
            "reply" if operation["command"] == "GetChildWorkflowExecution" => {
                let child = operation["child"].as_u64().and_then(|id| operations.get(&id));
                format!("{} starts", child.and_then(|item| item["name"].as_str()).unwrap_or("the child workflow"))
            }
            "reply" => format!("the result {} of {name}", event["value"]),
            _ => event.to_string(),
        });
    }
    lines.push(format!("      {number}. {}", events.join(", ")));
    for command in step.commands.as_array().into_iter().flatten() {
        let kind = command["command"].as_str().unwrap_or_default();
        if let Some(id) = command["id"].as_u64() {
            operations.insert(id, command.clone());
        }
        let text = match kind {
            "Ack" => continue,
            "CompleteWorkflow" if step.status == "cancelled" => "the workflow is cancelled".into(),
            "CompleteWorkflow" if command.get("failure").is_some() => format!("the workflow fails: {}", message(&command["failure"])),
            "CompleteWorkflow" => format!("the workflow returns {}", command["result"]),
            "NewTimer" => format!("NewTimer {} ({} s, {} ms)", command["id"], command["seconds"], command["milliseconds"]),
            "UpdateValidated" | "UpdateCompleted" if command.get("failure").is_some() => {
                format!("{kind} {}: {}", command["update"], message(&command["failure"]))
            }
            "UpdateCompleted" => format!("{kind} {}: {}", command["update"], command["result"]),
            "UpdateValidated" => format!("{kind} {}", command["update"]),
            "SideEffect" => format!("SideEffect {}", command["value"]),
            "Cancel" => {
                format!("Cancel {}", command["ids"].as_array().into_iter().flatten().map(|id| cancelled(id, operations, &args)).collect::<Vec<_>>().join(", "))
            }
            "Panic" => format!("Panic: {}", message(&command["failure"])),
            _ => match command["name"].as_str() {
                Some(name) => format!("{kind} {name}({})", args(&command["args"])),
                None => kind.to_string(),
            },
        };
        let sent = command["at"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
        if sent.is_empty() {
            lines.push(format!("         -> {text}"));
        } else {
            lines.push(format!("         -> {text} at {}", sent.join(" or ")));
        }
    }

    lines
}

fn case(outcome: &Outcome, options: &ModelOptions) -> ModelOptions {
    let standard = match &options.standard {
        Standard::Case { given } if !options.rules.contains_key(&outcome.rule) => Some(given.as_ref()),
        _ => None,
    };
    let given = options.rules.get(&outcome.rule).and_then(|rule| rule.given.as_ref()).or(standard);

    given.and_then(|given| given.narrow(options, &outcome.rule).ok()).unwrap_or_else(|| options.clone())
}

fn cancelled(id: &Value, operations: &HashMap<u64, Value>, args: &dyn Fn(&Value) -> String) -> String {
    let operation = id.as_u64().and_then(|id| operations.get(&id)).unwrap_or(&Value::Null);
    let name = operation["name"].as_str().unwrap_or_default();
    match operation["command"].as_str() {
        Some("ExecuteActivity") => format!("activity {id}: {name}({})", args(&operation["args"])),
        Some("ExecuteChildWorkflow") => format!("child workflow {id}: {name}({})", args(&operation["args"])),
        Some("ExecuteNexusOperation") => format!("Nexus operation {id}: {name}({})", args(&operation["args"])),
        Some("GetNexusOperationStarted") => format!("the start of Nexus operation {}", operation["start"]),
        Some("NewTimer") => format!("timer {id}"),
        _ => format!("operation {id}"),
    }
}

fn stays(outcome: &Outcome, start: usize, case: &ModelOptions) -> String {
    let task = start + 1;
    if FINISHED.contains(&outcome.trace[start].status.as_str().unwrap_or_default()) {
        return format!("      (the run ends in workflow task {task})");
    }
    if task < outcome.trace.len() {
        return format!("      (the run repeats the workflow tasks {task} to {} for ever)", outcome.trace.len());
    }
    let events = outcome.trace.iter().flat_map(|step| step.events.as_array().into_iter().flatten());
    let messages = events.filter(|event| matches!(event["event"].as_str(), Some("signal" | "update"))).count();
    let mut blocked = vec![];
    if case.signals.is_empty() && case.updates.is_empty() {
        blocked.push("a signal or an update".to_string());
    } else if messages >= case.max_messages {
        blocked.push(format!("more than maxMessages = {} signals and updates", case.max_messages));
    }
    if !case.cancellable {
        blocked.push("a cancel request".into());
    }
    if blocked.is_empty() {
        return format!("      (after workflow task {task} the run stays in this state for ever, because no signal, update or cancel request must arrive)");
    }

    format!("      (after workflow task {task} the run stays in this state for ever. The options do not allow {} to end the wait)", blocked.join(" or "))
}

fn message(mut failure: &Value) -> &str {
    while failure["message"] == "" && failure["previous"].is_object() {
        failure = &failure["previous"];
    }
    failure["message"].as_str().filter(|text| !text.is_empty()).or_else(|| failure["class"].as_str()).unwrap_or_default()
}

pub(crate) fn plain(value: &Value) -> Value {
    let entries = match value {
        Value::Array(entries) => entries,
        Value::Object(fields) => return Value::Object(fields.iter().map(|(name, field)| (name.clone(), plain(field))).collect()),
        other => return other.clone(),
    };
    if entries.iter().enumerate().all(|(i, entry)| entry["key"] == i) {
        return entries.iter().map(|entry| plain(&entry["value"])).collect();
    }
    let fields: Map<_, _> = entries
        .iter()
        .map(|entry| {
            let key = &entry["key"];
            (key.as_str().map_or_else(|| key.to_string(), str::to_string), plain(&entry["value"]))
        })
        .collect();
    Value::Object(fields)
}

pub(crate) fn possible_count(count: usize) -> String {
    if count == 0 { String::new() } else { format!(", {count} possible") }
}
