use crate::api;
use crate::api::given::{APPLICATION_FAILURE, CHILD_EXISTS, Given};
use crate::api::observed::Observed;
use crate::ast::Node;
use crate::compatible::undetermined;
use crate::compiler::OPAQUE;
use crate::error::{Error, Result};
use crate::model::{Model, Positions, cut_of, model_message, read_json, senders};
use crate::options::{Arguments, ModelOptions};
use crate::project::Project;
use crate::rules;
use crate::tla;
use crate::value::parse_value;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::slice;

const TRACE: &str = "trace.jsonl";
const CONFIG: &str = "conform.cfg";
const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Clone, Default)]
struct Line {
    lost: bool,
    task: usize,
    events: Vec<u64>,
    batch: Vec<Value>,
    inputs: Vec<Value>,
}

#[derive(Clone, Default)]
struct Reader {
    operations: HashMap<u64, (u64, String)>,
    names: HashMap<u64, String>,
    starts: HashMap<u64, String>,
    run_id: String,
    command_ids: HashMap<u64, String>,
    targets: HashMap<u64, String>,
    signal_namespaces: HashMap<u64, String>,
    child_namespaces: HashMap<String, String>,
    cancels: Vec<Cancel>,
    next: u64,
    tasks: usize,
    pending: Line,
    current: Line,
    lost: Vec<Line>,
    lines: Vec<Line>,
    messages: usize,
    protocol_from: Option<usize>,
    free_end: Option<usize>,
    updates: HashMap<String, String>,
    commands: Vec<Vec<(u64, String)>>,
    versions: Vec<(usize, String)>,
    effects: Vec<String>,
    outside_the_model: Vec<(u64, Error)>,
    failures: HashMap<u64, Observed>,
    worlds: Vec<String>,
}

#[derive(Clone)]
struct Cancel {
    scheduled: u64,
    task: usize,
    operation: u64,
    replies: Vec<u64>,
}

pub fn conform(project: &Project, class: &str, options: &ModelOptions, output: &Path, history: &Value) -> Result<Value> {
    let mut world = options.clone();
    let mut reader = match Reader::read(history, &mut world)? {
        Ok(reader) => reader,
        Err(verdict) => return Ok(verdict),
    };
    let model = Model::convert(project, class, &world)?;
    model.check_replay()?;
    reader.forget_unknown_results(&model.unknown)?;
    reader.find_worlds(project, &model, options)?;
    if !reader.signal_namespaces.is_empty() {
        for method in project.methods(class)? {
            for statement in &method.body {
                statement.any(&mut |node| {
                    if let Node::StaticMethod { name, arguments, .. } = node
                        && name == "newChildWorkflowStub"
                        && let Some(child) = arguments.first()
                        && let Ok(owner) = project.text(&child.value, class)
                        && let Ok(workflow) = project.workflow(&owner)
                    {
                        let mut namespace = String::new();
                        if let Some(options) = arguments.get(1) {
                            options.value.any(&mut |node| {
                                if let Node::Method { name, arguments, .. } = node
                                    && name == "withNamespace"
                                    && let Some(value) = arguments.first()
                                {
                                    namespace = project.text(&value.value, class).unwrap_or_default();
                                    return true;
                                }
                                false
                            });
                        }
                        reader
                            .child_namespaces
                            .entry(workflow.name)
                            .and_modify(|old| {
                                if old != &namespace {
                                    old.clear();
                                }
                            })
                            .or_insert(namespace);
                    }
                    false
                });
            }
        }
    }
    model.save(output)?;
    model.start_deadline();
    let name = format!("Replay{}", model.name);
    let effects = tla::sequence(reader.effects.drain(..));
    let replay = |reader: &Reader, answers: &[bool]| {
        let mut markers = reader.versions.iter().peekable();
        let versions = tla::sequence(reader.lines.iter().filter(|line| !line.lost).map_while(|line| {
            markers.peek()?;
            let mut values = "<<>>".to_owned();
            while let Some((_, marker)) = markers.next_if(|(task, _)| *task <= line.task) {
                values = format!("{marker} @@ {values}");
            }
            Some(values)
        }));
        let start = api::initial("", &model.module);
        let mut initial = format!("[versionMarkers |-> {versions}, childSequence |-> 0] @@ [Prepared({start}) EXCEPT !.replay = TRUE, !.effects = {effects}]");
        let mut run = "Runtime!Run(state, events)";
        if model.chooses {
            let answers = tla::sequence(answers.iter().map(|answer| tla::boolean(*answer).to_string()));
            initial = format!("[Runtime!Guessing({initial}) EXCEPT !.tape = {answers}]");
            run = "[Runtime!Run(state, events) EXCEPT !.answers = <<>>]";
        }
        let worlds = tla::sequence(reader.worlds.iter().cloned());
        format!(
            r#"---- MODULE {name} ----
EXTENDS {}
ReplayInit ==
    /\ state = {initial}
    /\ batch = <<>>

IsSent(operation) == operation.kind \notin {{"child", "childStart"}} \/ operation.status /= "cancelled"
HistoryId(id) == 1 + Cardinality({{i \in DOMAIN state.operations : i < id /\ IsSent(state.operations[i])}})
HistoryWorlds == {worlds}
HistoryError(error) ==
    LET same == {{i \in DOMAIN HistoryWorlds : HistoryWorlds[i] \in {{error, error.previous}}}}
    IN IF same = {{}} THEN Throwable(error.class, error.message, error.previous) ELSE [class |-> error.class, world |-> CHOOSE i \in same : TRUE]
HistoryEvent(e) == IF e.event = "reply" THEN Runtime!Reply(HistoryId(e.id), e.ok, IF e.ok THEN Runtime!ReplyValue(e) ELSE HistoryError(Runtime!ReplyValue(e))) ELSE e

ReplayNext ==
    \/ \E events \in Runtime!Batches(state) :
        /\ state' = {run}
        /\ batch' = [i \in DOMAIN events |-> HistoryEvent(events[i])]
    \/ \E id \in Runtime!Losable(state) : \E permits \in Runtime!Permissions(state, id) :
        /\ state' = Runtime!Lose(state, id, permits)
        /\ batch' = <<[event |-> "lost", id |-> HistoryId(id)]>>
    \/ Idle
====
"#,
            model.name
        )
    };
    let path = output.join(format!("{name}.tla"));
    let module = replay(&reader, &[]);
    std::fs::write(&path, &module)?;
    let mut null = "PhpNull".to_string();
    for event in reader.lines.iter().flat_map(|line| &line.batch) {
        let text = event.to_string();
        while text.contains(&null) {
            null.push('_');
        }
    }
    while model.module.contains(&null) || module.contains(&null) {
        null.push('_');
    }
    for event in reader.lines.iter_mut().flat_map(|line| &mut line.batch) {
        mark_nulls(event, &null);
    }
    std::fs::write(
        output.join(CONFIG),
        format!("INIT ReplayInit\nNEXT ReplayNext\nCONSTANTS\n    Null = {null}\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n"),
    )?;
    let mut scripts: Vec<Vec<bool>> = vec![vec![]];
    let mut furthest = Value::Null;
    let mut stopped = None;
    while let Some(script) = scripts.pop() {
        let module = |reader: &Reader| replay(reader, &script);
        match compared(&model, output, &name, reader.clone(), &module, options)? {
            Compared::Cut(loops) => stopped = Some(loops),
            Compared::NeedsAnswer => scripts.extend([false, true].map(|answer| [script.as_slice(), &[answer]].concat())),
            Compared::Verdict(verdict) if verdict["conforms"] != false => return Ok(verdict),
            Compared::Verdict(verdict) => {
                if verdict["task"].as_u64() > furthest["task"].as_u64() {
                    furthest = verdict;
                }
            }
        }
    }

    Ok(stopped.map_or(furthest, |loops| undetermined(format!("The history needs a round that the model does not run. {}", rules::stopped(&loops)))))
}

enum Compared {
    Cut(Vec<String>),
    NeedsAnswer,
    Verdict(Value),
}

fn compared(model: &Model, output: &Path, name: &str, mut reader: Reader, replay: &dyn Fn(&Reader) -> String, options: &ModelOptions) -> Result<Compared> {
    let path = output.join(format!("{name}.tla"));
    if model.chooses {
        std::fs::write(&path, replay(&reader))?;
    }
    for cancel in std::mem::take(&mut reader.cancels) {
        let Some(task) = reader.lines.iter().position(|line| !line.lost && line.task == cancel.task).filter(|_| !cancel.replies.is_empty()) else {
            continue;
        };
        let report = match run(model, output, name, &reader.lines[..=task])? {
            Ok(report) => report,
            Err(verdict) => return Ok(Compared::Verdict(verdict)),
        };
        let state = report["behavior"].as_array().and_then(|states| states.last()).map_or(Value::Null, model_state);
        let ids = operation_ids(&state);
        let activity = operation(&state, ids.get(cancel.operation.wrapping_sub(1) as usize).copied().unwrap_or_default());
        if activity["wait"] == false && activity["cancelled"] == true {
            reader.remove(&cancel.replies);
            if !reader.versions.is_empty() {
                std::fs::write(&path, replay(&reader))?;
            }
        }
    }
    let mut report = match run(model, output, name, &reader.lines)? {
        Ok(report) => report,
        Err(verdict) => return Ok(Compared::Verdict(verdict)),
    };

    let last = report["behavior"].as_array().and_then(|states| states.last()).map_or(Value::Null, model_state);
    let loops = cut_of(&last);
    if last["asked"] == true || !loops.is_empty() {
        let matched = if report["status"] == "conforms" { reader.lines.len() } else { report["line"].as_u64().map_or(0, |line| line as usize - 1) };
        report["behavior"].as_array_mut().map(Vec::pop);
        let prefix = reader.finish(&report, matched - 1, reader.lines[matched - 1].task.saturating_sub(1), &model.positions)?;

        return Ok(match prefix["conforms"] == false {
            true => Compared::Verdict(prefix),
            false if loops.is_empty() => Compared::NeedsAnswer,
            false => Compared::Cut(loops),
        });
    }

    match report["status"].as_str() {
        Some("conforms") => reader.finish(&report, reader.lines.len(), reader.tasks, &model.positions).map(Compared::Verdict),
        Some("mismatch") => {
            let index = report["line"].as_u64().map_or(0, |line| line as usize - 1);
            let line = &reader.lines[index];
            let task = line.task.min(reader.tasks);
            if index > 0 {
                let prefix = reader.finish(&report, index, line.task.saturating_sub(1), &model.positions)?;
                if prefix["conforms"] == false {
                    return Ok(Compared::Verdict(prefix));
                }
            }
            let message = reader.explain(index, task, options);
            Ok(Compared::Verdict(json!({ "conforms": false, "task": task, "events": line.events, "message": message })))
        }
        _ => Err(Error::Project(format!("The model checker stops with an error: {}", model_message(report["message"].as_str().unwrap_or_default())))),
    }
}

fn run(model: &Model, output: &Path, name: &str, lines: &[Line]) -> Result<std::result::Result<Value, Value>> {
    let trace: Vec<_> = lines
        .iter()
        .map(|line| json!({ "action": "ReplayNext", "state": { "batch": line.batch.iter().map(with_world).collect::<Vec<_>>() } }).to_string())
        .collect();
    std::fs::write(output.join(TRACE), trace.join("\n") + "\n")?;
    let arguments = ["conform", "-json", "-behavior", "-trace", TRACE, "-config", CONFIG, &format!("{name}.tla")].map(String::from);
    let result = match model.start_checker(output, &arguments)? {
        Ok(result) => result,
        Err(status) => return Ok(Err(undetermined(model.limit_message(&json!({ "status": status }), None)))),
    };

    read_json(&result.stdout).map(Ok).map_err(|_| Error::Project(format!("The model checker stops with an error: {}", result.text())))
}

fn model_state(step: &Value) -> Value {
    parse_value(step["state"]["state"].as_str().unwrap_or_default())
}

fn operation_ids(state: &Value) -> Vec<u64> {
    let mut ids: Vec<u64> = match &state["operations"] {
        Value::Array(items) => (1..=items.len() as u64).collect(),
        Value::Object(items) => items.keys().filter_map(|id| id.parse().ok()).collect(),
        _ => vec![],
    };
    ids.retain(|id| is_sent(operation(state, *id)));
    ids.sort_unstable();

    ids
}

fn is_sent(operation: &Value) -> bool {
    !matches!(operation["kind"].as_str(), Some("child" | "childStart")) || operation["status"] != "cancelled"
}

fn operation(state: &Value, id: u64) -> &Value {
    let operations = &state["operations"];
    match operations {
        Value::Array(items) if id > 0 => items.get(id as usize - 1).unwrap_or(&Value::Null),
        Value::Object(_) => &operations[id.to_string()],
        _ => &Value::Null,
    }
}

fn named(kind: &str, name: &Value) -> String {
    let name = name.as_str().unwrap_or_default();
    let name = match kind {
        "ExecuteActivity" | "ExecuteChildWorkflow" if !name.ends_with('.') => name.rsplit('.').next().unwrap_or_default(),
        _ => name,
    };
    format!("{kind} {name}")
}

fn commands(
    state: &Value,
    run_id: &str,
    command_ids: &mut Vec<(usize, String)>,
    targets: &mut Vec<(usize, u64)>,
    updates: Option<&HashMap<String, String>>,
    positions: &Positions,
    sent: &mut Vec<Option<Vec<String>>>,
) -> Vec<String> {
    let mut result = vec![];
    for group in state["commands"].as_array().into_iter().flatten() {
        for command in group.as_array().into_iter().flatten() {
            let kind = command["command"].as_str().unwrap_or_default();
            match kind {
                "ExecuteActivity" => {
                    command_ids.push((result.len(), command["activityId"].as_str().unwrap_or_default().into()));
                    result.push(named(kind, &command["name"]));
                }
                "ExecuteChildWorkflow" if is_sent(operation(state, command["id"].as_u64().unwrap_or_default())) => {
                    if let Some(id) = command["workflowId"].as_str() {
                        command_ids.push((result.len(), id.into()));
                    } else if let Some(number) = command["childNumber"].as_u64() {
                        command_ids.push((result.len(), format!("{run_id}_{number}")));
                    }
                    result.push(named(kind, &command["name"]));
                }
                "SignalExternalWorkflow" => {
                    match command["workflow"].as_str() {
                        Some(workflow) => command_ids.push((result.len(), workflow.into())),
                        None => targets.push((result.len(), command["child"].as_u64().unwrap_or_default())),
                    }
                    result.push(named(kind, &command["name"]));
                }
                "NewTimer" | "ContinueAsNew" => result.push(kind.into()),
                "SideEffect" => result.push("RecordMarker SideEffect".into()),
                "ExecuteLocalActivity" => result.push("RecordMarker LocalActivity".into()),
                "UpsertWorkflowSearchAttributes" | "UpsertWorkflowTypedSearchAttributes" => result.push("UpsertSearchAttributes".into()),
                "UpdateValidated" | "UpdateCompleted" => {
                    if let Some(updates) = updates {
                        let key = command["update"].as_str().unwrap_or_default();
                        let id = updates.get(key).map_or(key, String::as_str);
                        let action = match kind {
                            "UpdateCompleted" => "UpdateCompleted",
                            _ if command.get("failure").is_some() => "UpdateRejected",
                            _ => "UpdateAccepted",
                        };
                        result.push(format!("{action} {id}"));
                    }
                }
                "CompleteWorkflow" => result.push(
                    match command["failure"]["class"].as_str() {
                        Some("CanceledFailure") => "CancelWorkflow",
                        Some(_) => "FailWorkflow",
                        None => "CompleteWorkflow",
                    }
                    .into(),
                ),
                "Cancel" => {
                    for id in command["ids"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                        let cancelled = operation(state, id);
                        let kind = match cancelled["kind"].as_str().filter(|_| is_sent(cancelled)) {
                            Some("activity") => "CancelActivity",
                            Some("timer") => "CancelTimer",
                            Some("child") => "RequestCancelExternalWorkflow",
                            _ => continue,
                        };
                        targets.push((result.len(), id));
                        result.push(kind.into());
                    }
                }
                _ => {}
            }
            sent.resize(result.len(), senders(command, positions).cloned());
        }
    }
    result
}

impl Reader {
    fn read(history: &Value, options: &mut ModelOptions) -> Result<std::result::Result<Self, Value>> {
        let mut reader = Self::default();
        let mut effects = vec![];
        let mut version = false;
        for event in history["events"].as_array().into_iter().flatten() {
            let id = number(&event["eventId"]);
            let Some(kind) = event["eventType"].as_str().map(event_type) else {
                return Err(Error::Project(format!("The history event {id} has no field eventType.")));
            };
            let attributes =
                event.as_object().and_then(|fields| fields.iter().find(|(name, _)| name.ends_with("EventAttributes"))).map_or(&Value::Null, |(_, value)| value);
            let payloads = |value: &Value| decode(value, id, &kind);
            let after_version = version;
            version = kind == "MarkerRecorded" && attributes["markerName"] == "Version";
            match kind.as_str() {
                "WorkflowExecutionStarted" => {
                    reader.run_id = attributes["originalExecutionRunId"].as_str().unwrap_or_default().into();
                    let arguments = payloads(&attributes["input"])?;
                    if options.arguments_omitted {
                        options.arguments = Arguments::List(arguments.clone());
                        options.arguments_omitted = false;
                    }
                    let start = match &options.arguments {
                        Arguments::List(list) if *list == arguments => json!({ "event": "start" }),
                        Arguments::Named(tuples) => match tuples.iter().find(|(_, list)| **list == arguments) {
                            Some((name, _)) => json!({ "event": "start", "arguments": name }),
                            None => return Ok(Err(started(id, &arguments))),
                        },
                        Arguments::List(_) => return Ok(Err(started(id, &arguments))),
                    };
                    reader.push(id, start, Value::Array(arguments));
                }
                "WorkflowTaskStarted" => {
                    reader.tasks += 1;
                    reader.start_task();
                }
                "WorkflowTaskCompleted" => {
                    reader.commands.push(vec![]);
                    for flag in attributes["sdkMetadata"]["langUsedFlags"].as_array().into_iter().flatten() {
                        if !matches!(flag.as_u64(), Some(1..=9)) {
                            return Err(Error::Project(format!("The history event {id} {kind} has an unknown SDK flag {flag}.")));
                        }
                        if flag == 3 {
                            reader.protocol_from.get_or_insert(reader.commands.len());
                        }
                    }
                }
                "MarkerRecorded" => {
                    let details = &attributes["details"];
                    let marker = attributes["markerName"].as_str().unwrap_or_default();
                    if !matches!(marker, "Version" | "MutableSideEffect") {
                        reader.command(id, format!("RecordMarker {marker}"));
                    }
                    if marker == "SideEffect" {
                        let ids = payloads(&details["side-effect-id"])?;
                        let effect = match ids.as_slice() {
                            [id] => id.as_u64(),
                            _ => None,
                        };
                        effects.push((reader.tasks, effect, id, payloads(&details["data"])?));
                    } else if marker == "Version" {
                        let changes = payloads(&details["change-id"])?;
                        let versions = payloads(&details["version"])?;
                        let ([Value::String(change)], [Value::Number(version)]) = (changes.as_slice(), versions.as_slice()) else {
                            return Err(Error::Project(format!("The history event {id} {kind} needs a change ID and a version.")));
                        };
                        if !version.is_i64() {
                            return Err(Error::Project(format!("The history event {id} {kind} needs an integer version.")));
                        }
                        reader.versions.push((reader.tasks, format!("({} :> {})", tla::string(change), tla::literal(&versions[0]))));
                    }
                }
                "UpsertWorkflowSearchAttributes" => {
                    let fields = attributes["searchAttributes"]["indexedFields"]
                        .as_object()
                        .filter(|fields| !fields.is_empty())
                        .ok_or_else(|| Error::Project(format!("The history event {id} {kind} has no search attributes.")))?;
                    if !after_version || !fields.contains_key("TemporalChangeVersion") {
                        reader.command(id, "UpsertSearchAttributes");
                    }
                }
                "WorkflowTaskScheduled" | "ExternalWorkflowExecutionCancelRequested" => {}
                "WorkflowExecutionCompleted" => reader.command(id, "CompleteWorkflow"),
                "WorkflowExecutionFailed" | "WorkflowExecutionCanceled" | "WorkflowExecutionTerminated" | "WorkflowExecutionTimedOut" => {
                    reader.free_end = Some(reader.commands.len());
                }
                "WorkflowExecutionContinuedAsNew" => reader.command(id, "ContinueAsNew"),
                "ActivityTaskScheduled" => {
                    let name = &attributes["activityType"]["name"];
                    reader.starts.insert(reader.next + 1, id.to_string());
                    reader.command_ids.insert(id, attributes["activityId"].as_str().unwrap_or_default().into());
                    reader.command(id, named("ExecuteActivity", name));
                    reader.schedule(id, kind, 1, name.as_str());
                }
                "StartChildWorkflowExecutionInitiated" => {
                    let name = &attributes["workflowType"]["name"];
                    let workflow_id = attributes["workflowId"].as_str().unwrap_or_default();
                    reader.starts.insert(reader.next + 1, workflow_id.into());
                    reader.command_ids.insert(id, workflow_id.into());
                    reader.command(id, named("ExecuteChildWorkflow", name));
                    reader.schedule(id, kind, 2, name.as_str());
                }
                "SignalExternalWorkflowExecutionInitiated" => {
                    if let Some(namespace) = attributes["namespace"].as_str() {
                        reader.signal_namespaces.insert(id, namespace.into());
                    }
                    let workflow_id = attributes["workflowExecution"]["workflowId"].as_str().unwrap_or_default();
                    reader.command_ids.insert(id, workflow_id.into());
                    reader.targets.insert(id, workflow_id.into());
                    reader.command(id, named("SignalExternalWorkflow", &attributes["signalName"]));
                    reader.schedule(id, kind, 1, None);
                }
                "TimerStarted" => {
                    reader.starts.insert(reader.next + 1, attributes["timerId"].as_str().unwrap_or_default().into());
                    reader.command(id, "NewTimer");
                    reader.schedule(id, kind, 1, None);
                }
                "TimerCanceled" => {
                    reader.targets.insert(id, attributes["timerId"].as_str().unwrap_or_default().into());
                    reader.command(id, "CancelTimer");
                }
                "RequestCancelExternalWorkflowExecutionInitiated" => {
                    reader.targets.insert(id, attributes["workflowExecution"]["workflowId"].as_str().unwrap_or_default().into());
                    reader.command(id, "RequestCancelExternalWorkflow");
                }
                "ActivityTaskCancelRequested" => {
                    reader.command(id, "CancelActivity");
                    let scheduled = number(&attributes["scheduledEventId"]);
                    reader.targets.insert(id, scheduled.to_string());
                    let operation = reader.operations.get(&scheduled).map_or(0, |(id, _)| *id);
                    reader.cancels.push(Cancel { scheduled, task: reader.tasks, operation, replies: vec![] });
                }
                "ActivityTaskStarted"
                | "ActivityTaskCompleted"
                | "ActivityTaskFailed"
                | "ActivityTaskTimedOut"
                | "ActivityTaskCanceled"
                | "TimerFired"
                | "ChildWorkflowExecutionStarted"
                | "ChildWorkflowExecutionCompleted"
                | "ChildWorkflowExecutionFailed"
                | "StartChildWorkflowExecutionFailed"
                | "ExternalWorkflowExecutionSignaled"
                | "SignalExternalWorkflowExecutionFailed" => {
                    let (field, expected) = match kind.as_str() {
                        "TimerFired" => ("startedEventId", "TimerStarted"),
                        "ExternalWorkflowExecutionSignaled" | "SignalExternalWorkflowExecutionFailed" => {
                            ("initiatedEventId", "SignalExternalWorkflowExecutionInitiated")
                        }
                        "StartChildWorkflowExecutionFailed"
                        | "ChildWorkflowExecutionStarted"
                        | "ChildWorkflowExecutionCompleted"
                        | "ChildWorkflowExecutionFailed" => ("initiatedEventId", "StartChildWorkflowExecutionInitiated"),
                        _ => ("scheduledEventId", "ActivityTaskScheduled"),
                    };
                    let scheduled = number(&attributes[field]);
                    let Some(&(operation, ref source)) = reader.operations.get(&scheduled) else {
                        let events: Vec<_> = reader.pending.events.iter().copied().chain([id]).collect();
                        let message = format!("The history event {id} {kind} refers to an operation that the workflow did not start.");
                        return Ok(Err(json!({ "conforms": false, "task": reader.tasks + 1, "events": events, "message": message })));
                    };
                    if source != expected {
                        let message = format!("The history event {id} {kind} refers to the operation of the event {scheduled} {source}.");
                        return Ok(Err(json!({ "conforms": false, "task": reader.tasks + 1, "events": [id], "message": message })));
                    }
                    if kind == "ActivityTaskStarted" {
                        let attempt = attributes["attempt"].as_u64().unwrap_or(1);
                        if attempt > i32::MAX as u64 {
                            return Err(Error::Project(format!(
                                "The history event {id} {kind} has the attempt {attempt}, which is larger than {}, the largest value of the field attempt.",
                                i32::MAX
                            )));
                        }
                        for _ in 1..attempt.min((options.lost_attempts as u64).saturating_add(2)) {
                            reader.lost.push(lost(id, operation, reader.tasks + 1));
                        }
                        continue;
                    }
                    if let Some(cancel) = reader.cancels.iter_mut().find(|cancel| cancel.scheduled == scheduled) {
                        cancel.replies.push(id);
                    }
                    match kind.as_str() {
                        "ActivityTaskCompleted" | "ChildWorkflowExecutionCompleted" => {
                            let value = decoded(&attributes["result"], id, &kind)?.into_iter().next().unwrap_or(Value::Null);
                            if let Err(error) = in_the_model(slice::from_ref(&value), id, &kind) {
                                reader.outside_the_model.push((operation, error));
                            }
                            reader.reply(id, operation, Ok(value));
                        }
                        "ActivityTaskCanceled" => {
                            reader.reply(id, operation, Err(wrapped("ActivityFailure", json!({ "class": "CanceledFailure", "message": "", "previous": null }))))
                        }
                        "TimerFired" => reader.reply(id, operation, Ok(json!([]))),
                        "ChildWorkflowExecutionStarted" => reader.reply(id, operation + 1, Ok(Value::Null)),
                        "ExternalWorkflowExecutionSignaled" => reader.reply(id, operation, Ok(Value::Null)),
                        "SignalExternalWorkflowExecutionFailed" => reader.fail(id, operation, None, application("unknown external workflow execution")),
                        "StartChildWorkflowExecutionFailed" => {
                            reader.fail(id, operation, Some("ChildWorkflowFailure"), application(CHILD_EXISTS));
                            reader.fail(id, operation + 1, Some("ChildWorkflowFailure"), application(CHILD_EXISTS));
                        }
                        _ => {
                            let is_lost = attributes["retryState"] == "RETRY_STATE_MAXIMUM_ATTEMPTS_REACHED" && kind == "ActivityTaskTimedOut";
                            if is_lost {
                                reader.lost.push(lost(id, operation, reader.tasks + 1));
                            }
                            let class = if kind == "ChildWorkflowExecutionFailed" { "ChildWorkflowFailure" } else { "ActivityFailure" };
                            let mut failure = failure(id, &attributes["failure"])?;
                            failure.is_lost = is_lost;
                            reader.fail(id, operation, Some(class), failure);
                        }
                    }
                }
                "WorkflowExecutionSignaled" => {
                    let arguments = payloads(&attributes["input"])?;
                    let name = attributes["signalName"].as_str().unwrap_or_default();
                    reader.push(id, json!({ "event": "signal", "message": { name: arguments.iter().map(php).collect::<Vec<_>>() } }), Value::Array(arguments));
                }
                "WorkflowExecutionCancelRequested" => reader.push(id, json!({ "event": "cancel" }), Value::Null),
                "WorkflowExecutionUpdateCompleted" => {
                    if reader.protocol_from.is_some() {
                        reader.command(id, named("UpdateCompleted", &attributes["meta"]["updateId"]));
                    }
                }
                "WorkflowExecutionUpdateAccepted" => {
                    let update = &attributes["protocolInstanceId"];
                    if reader.protocol_from.is_some() {
                        reader.command(id, named("UpdateAccepted", update));
                    }
                    let input = &attributes["acceptedRequest"]["input"];
                    let arguments = payloads(&input["args"])?;
                    let name = input["name"].as_str().unwrap_or_default();
                    reader.current.events.push(id);
                    reader
                        .current
                        .batch
                        .push(json!({ "event": "update", "update": update, "message": { name: arguments.iter().map(php).collect::<Vec<_>>() } }));
                    reader.current.inputs.push(Value::Array(arguments));
                }
                _ => return Err(Error::Project(format!("The history event {id} {kind} is not supported."))),
            }
        }
        reader.start_task();
        effects.sort_by_key(|(task, effect, _, _)| (*task, *effect));
        for (task, effect, id, data) in effects {
            let expected = reader.effects.len() as u64 + 1;
            if effect != Some(expected) || data.len() != 1 {
                return Ok(Err(json!({
                    "conforms": false, "task": task, "events": [id],
                    "message": format!("The history event {id} must give the ID {expected} and the result of the side effect.")
                })));
            }
            reader.effects.push(tla::record(&[("value", tla::literal(&data[0]))]));
        }

        Ok(Ok(reader))
    }

    fn command(&mut self, id: u64, command: impl Into<String>) {
        if let Some(task) = self.commands.last_mut() {
            task.push((id, command.into()));
        }
    }

    fn schedule(&mut self, event: u64, kind: String, ids: u64, name: Option<&str>) {
        self.operations.insert(event, (self.next + 1, kind));
        if let Some(name) = name {
            self.names.insert(self.next + 1, name.into());
        }
        self.next += ids;
    }

    fn push(&mut self, id: u64, event: Value, input: Value) {
        self.pending.events.push(id);
        self.pending.batch.push(event);
        self.pending.inputs.push(input);
    }

    fn reply(&mut self, event: u64, operation: u64, result: std::result::Result<Value, Value>) {
        let key = operation.to_string();
        let (reply, input) = match result {
            Ok(value) => (json!({ "event": "reply", "id": operation, "ok": true, "value": { &key: php(&value) } }), value),
            Err(error) => (json!({ "event": "reply", "id": operation, "ok": false, "error": { &key: error } }), Value::Null),
        };
        self.push(event, reply, input);
    }

    fn fail(&mut self, event: u64, operation: u64, wrapper: Option<&str>, failure: Observed) {
        let error = json!({ "class": failure.class, "message": failure.message, "previous": null });
        self.reply(event, operation, Err(wrapper.map_or(error.clone(), |class| wrapped(class, error))));
        self.failures.insert(operation, failure);
    }

    fn forget_unknown_results(&mut self, unknown: &[String]) -> Result<()> {
        let is_unknown = |names: &HashMap<u64, String>, operation: u64| names.get(&operation).is_some_and(|name| unknown.contains(name));
        if let Some(index) = self.outside_the_model.iter().position(|(operation, _)| !is_unknown(&self.names, *operation)) {
            return Err(self.outside_the_model.swap_remove(index).1);
        }
        for event in self.lines.iter_mut().flat_map(|line| &mut line.batch).filter(|event| event["event"] == "reply" && event["ok"] == true) {
            let operation = event["id"].as_u64().unwrap_or_default();
            if is_unknown(&self.names, operation) {
                event["value"] = json!({ operation.to_string(): OPAQUE });
            }
        }

        Ok(())
    }

    fn find_worlds(&mut self, project: &Project, model: &Model, options: &ModelOptions) -> Result<()> {
        for (operation, failure) in &self.failures {
            let Some(name) = self.names.get(operation).or_else(|| self.names.get(&(operation - 1))) else { continue };
            let listed = options.operation(&options.failures, name).map_or(&[][..], Vec::as_slice);
            let mut world = None;
            for limits in model.limits.get(name).into_iter().flatten() {
                world = world.or(model.questions.world_of(failure, listed, limits, &|class, target| project.is_a(class, target))?);
            }
            if let Some(world) = world.as_ref().filter(|world| !self.worlds.contains(world)) {
                self.worlds.push(world.clone());
            }
            let position = self.worlds.iter().position(|known| Some(known) == world.as_ref()).map_or(0, |index| index + 1);
            for event in self.lines.iter_mut().flat_map(|line| &mut line.batch).filter(|event| event["event"] == "reply" && event["id"] == *operation) {
                event["error"][operation.to_string()]["world"] = json!(position);
            }
        }

        Ok(())
    }

    fn start_task(&mut self) {
        let mut task = std::mem::take(&mut self.current);
        let mut order: Vec<usize> = (0..task.batch.len()).collect();
        order.sort_by_key(|&index| rank(&task.batch[index]));
        for &index in &order {
            if task.batch[index]["event"] == "update" {
                let key = format!("update-{}", self.messages + 1);
                self.updates.insert(key.clone(), task.batch[index]["update"].as_str().unwrap_or_default().into());
                task.batch[index]["update"] = Value::String(key);
            }
            if matches!(task.batch[index]["event"].as_str(), Some("signal" | "update")) {
                self.messages += 1;
            }
        }
        let pick = |items: &mut Vec<Value>| order.iter().map(|&index| items[index].take()).collect();
        let sorted = Line {
            lost: false,
            task: task.task,
            events: order.iter().map(|&index| task.events[index]).collect(),
            batch: pick(&mut task.batch),
            inputs: pick(&mut task.inputs),
        };
        if !sorted.batch.is_empty() {
            self.lines.push(sorted);
        }
        self.lines.append(&mut self.lost);
        self.current = Line { task: self.tasks, ..std::mem::take(&mut self.pending) };
    }

    fn remove(&mut self, events: &[u64]) {
        for line in &mut self.lines {
            let kept: Vec<_> = (0..line.events.len()).filter(|&index| !events.contains(&line.events[index])).collect();
            line.batch = kept.iter().map(|&index| line.batch[index].take()).collect();
            line.inputs = kept.iter().map(|&index| line.inputs[index].take()).collect();
            line.events = kept.iter().map(|&index| line.events[index]).collect();
        }
        self.lines.retain(|line| !line.batch.is_empty());
    }

    fn finish(&self, report: &Value, count: usize, tasks: usize, positions: &Positions) -> Result<Value> {
        let behavior = report["behavior"]
            .as_array()
            .filter(|steps| steps.len() >= count)
            .ok_or_else(|| Error::Project("The model checker did not return all workflow tasks.".into()))?;
        let steps = &behavior[behavior.len() - count..];
        let mut lines = self.lines.iter().zip(steps).filter(|(line, _)| !line.lost).peekable();
        for (index, recorded) in self.commands.iter().take(tasks).enumerate() {
            let task = index + 1;
            let mut targets = vec![];
            let mut command_ids = vec![];
            let updates = self.protocol_from.filter(|from| task >= *from).map(|_| &self.updates);
            let mut sent = vec![];
            let mut code = if let Some((line, step)) = lines.next_if(|(line, _)| line.task == task) {
                let state = model_state(step);
                let unsupported = &state["unsupportedVersion"];
                if let Some(change) = unsupported[0].as_str() {
                    let version = &unsupported[1];
                    let minimum = &unsupported[2];
                    let maximum = &unsupported[3];
                    let message = if version.as_i64() < minimum.as_i64() {
                        format!(
                            "[TMPRL1100] Workflow code removed support of version {version}. for \"{change}\" changeID. The oldest supported version is {minimum}"
                        )
                    } else {
                        format!(
                            "[TMPRL1100] Workflow code is too old to support version {version} for \"{change}\" changeID. The maximum supported version is {maximum}"
                        )
                    };
                    return Ok(json!({"conforms": false, "task": task, "events": line.events, "message": message}));
                }
                let code = commands(&state, &self.run_id, &mut command_ids, &mut targets, updates, positions, &mut sent);
                if !targets.is_empty() {
                    let ids = operation_ids(&state);
                    for (_, id) in &mut targets {
                        *id = ids.binary_search(id).map_or(0, |index| index as u64 + 1);
                    }
                }
                code
            } else {
                vec![]
            };
            if self.free_end == Some(task)
                && matches!(code.last().map(String::as_str), Some("CompleteWorkflow" | "FailWorkflow" | "CancelWorkflow" | "ContinueAsNew"))
            {
                code.pop();
            }
            let (events, mut history): (Vec<_>, Vec<_>) = recorded.iter().cloned().unzip();
            if history == code {
                for (index, id) in command_ids {
                    let event = events[index];
                    let actual = &self.command_ids[&event];
                    let expected = if id.is_empty() { event.to_string() } else { id };
                    if actual != &expected {
                        history[index].push_str(&format!(" id {actual}"));
                        code[index].push_str(&format!(" id {expected}"));
                    }
                }
                for (index, operation) in targets {
                    let target = &self.targets[&events[index]];
                    let start = self.starts.get(&operation).map_or("unknown", String::as_str);
                    if let Some(actual) = self.signal_namespaces.get(&events[index])
                        && let Some(expected) = self.names.get(&operation).and_then(|name| self.child_namespaces.get(name))
                        && !matches!(expected.as_str(), "" | "ReplayNamespace")
                        && actual != expected
                    {
                        history[index].push_str(&format!(" namespace {actual}"));
                        code[index].push_str(&format!(" namespace {expected}"));
                    }
                    if target != start {
                        history[index].push_str(&format!(" {target}"));
                        code[index].push_str(&format!(" {start}"));
                    }
                }
            }
            if history != code {
                return Ok(json!({
                    "conforms": false, "task": task, "events": events, "history": history,
                    "code": code.iter().zip(&sent).map(|(code, sent)| match sent {
                        Some(sent) => json!({"command": code, "at": sent}),
                        None => json!({"command": code}),
                    }).collect::<Vec<_>>(),
                    "message": format!("The workflow task {task} of the history sends other commands than the code.")
                }));
            }
        }
        Ok(json!({ "conforms": true, "tasks": self.tasks }))
    }

    fn explain(&self, index: usize, task: usize, options: &ModelOptions) -> String {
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

fn started(id: u64, arguments: &[Value]) -> Value {
    json!({ "conforms": false, "task": 1, "events": [id], "message": format!("The run starts with the arguments {}, and the world does not list them.", json!(arguments)) })
}

fn rank(event: &Value) -> u8 {
    match event["event"].as_str() {
        Some("start") => 0,
        Some("signal" | "cancel") => 1,
        Some("reply") => 2,
        _ => 3,
    }
}

fn number(value: &Value) -> u64 {
    value.as_str().and_then(|text| text.parse().ok()).unwrap_or_default()
}

fn event_type(name: &str) -> String {
    let capitalized = |word: &str| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_string() + &letters.as_str().to_lowercase()).unwrap_or_default()
    };
    name.strip_prefix("EVENT_TYPE_").unwrap_or(name).split('_').map(capitalized).collect()
}

fn decode(payloads: &Value, id: u64, kind: &str) -> Result<Vec<Value>> {
    let values = decoded(payloads, id, kind)?;
    in_the_model(&values, id, kind)?;

    Ok(values)
}

pub(crate) fn decoded(payloads: &Value, id: u64, kind: &str) -> Result<Vec<Value>> {
    let mut values = vec![];
    for payload in payloads["payloads"].as_array().into_iter().flatten() {
        let encoding = String::from_utf8(base64(payload["metadata"]["encoding"].as_str().unwrap_or_default())).unwrap_or_default();
        values.push(match encoding.as_str() {
            "binary/null" => Value::Null,
            "json/plain" => serde_json::from_slice(&base64(payload["data"].as_str().unwrap_or_default()))
                .map_err(|error| Error::Project(format!("The history event {id} {kind} has a payload that is not JSON: {error}.")))?,
            other => {
                return Err(Error::Project(format!(
                    "The history event {id} {kind} has a payload with the encoding {other}, and only json/plain and binary/null are supported."
                )));
            }
        });
    }

    Ok(values)
}

fn in_the_model(values: &[Value], id: u64, kind: &str) -> Result<()> {
    if let Some(number) = values.iter().find_map(tla::outside_the_model) {
        return Err(Error::Project(format!(
            "The history event {id} {kind} contains the number {number}. The model has only integers from -{0} to {0}.",
            tla::LARGEST_INTEGER
        )));
    }

    Ok(())
}

fn base64(text: &str) -> Vec<u8> {
    let mut bytes = vec![];
    let mut buffer = 0u32;
    let mut bits = 0;
    for symbol in text.bytes().filter_map(|symbol| BASE64.iter().position(|other| *other == symbol)) {
        buffer = buffer << 6 | symbol as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }

    bytes
}

fn mark_nulls(value: &mut Value, name: &str) {
    match value {
        Value::Null => *value = json!(name),
        Value::Array(items) => items.iter_mut().for_each(|item| mark_nulls(item, name)),
        Value::Object(fields) => fields.values_mut().for_each(|field| mark_nulls(field, name)),
        _ => {}
    }
}

fn php(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().enumerate().map(|(key, item)| json!({ "key": key, "value": php(item) })).collect(),
        Value::Object(fields) => fields.iter().map(|(name, item)| json!({ "key": key(name), "value": php(item) })).collect(),
        other => other.clone(),
    }
}

fn key(name: &str) -> Value {
    match name.parse::<i64>() {
        Ok(number) if number.to_string() == name => json!(number),
        _ => json!(name),
    }
}

fn with_world(event: &Value) -> Value {
    let mut event = event.clone();
    for error in
        event.get_mut("error").and_then(Value::as_object_mut).into_iter().flat_map(|errors| errors.values_mut()).filter(|error| error["world"].is_u64())
    {
        *error = json!({ "class": error["class"], "world": error["world"] });
    }

    event
}

fn failure(id: u64, value: &Value) -> Result<Observed> {
    let mut class = "ApplicationFailure";
    if let Some(fields) = value.as_object() {
        for key in fields.keys().filter(|key| key.ends_with("FailureInfo")) {
            class = match key.as_str() {
                "applicationFailureInfo" => "ApplicationFailure",
                "timeoutFailureInfo" => "TimeoutFailure",
                "canceledFailureInfo" => "CanceledFailure",
                "terminatedFailureInfo" => "TerminatedFailure",
                "serverFailureInfo" => "ServerFailure",
                "activityFailureInfo" => "ActivityFailure",
                "childWorkflowExecutionFailureInfo" => "ChildWorkflowFailure",
                "nexusHandlerFailureInfo" => "HandlerException",
                _ => return Err(Error::Project(format!("The history event {id} has the failure {key}, which is not supported."))),
            };
        }
    }
    let previous = if value["cause"].is_null() { None } else { Some(failure(id, &value["cause"])?) };

    Ok(Observed::new(class, value, previous))
}

fn lost(event: u64, operation: u64, task: usize) -> Line {
    Line { lost: true, task, events: vec![event], batch: vec![json!({ "event": "lost", "id": operation })], inputs: vec![Value::Null] }
}

fn application(message: &str) -> Observed {
    Observed::new(APPLICATION_FAILURE, &json!({ "message": message, "applicationFailureInfo": {} }), None)
}

fn wrapped(class: &str, previous: Value) -> Value {
    json!({ "class": class, "message": "", "previous": previous })
}
