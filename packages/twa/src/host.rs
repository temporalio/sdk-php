use crate::children;
use crate::error::{Error, INSTALL_PHP, Result};
use crate::model::CommandName;
use crate::options::{Arguments, Flags};
use crate::process_exit;
use crate::rules::{Call, label};
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufRead, BufReader, PipeReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const WORKER: &str = include_str!("../php/worker/worker.php");
const FRAME_READER: &str = include_str!("../php/worker/FrameReader.php");
const ERRORS: &str = "errors.txt";
const TASK_CPU: Duration = Duration::from_secs(5);
const CPU_CHECK: Duration = Duration::from_millis(20);
const TASK_WALL_TIMEOUT: Duration = Duration::from_secs(300);
const OPEN: &str = "open";
const REPORTS: i32 = 3;
const TIMER_MARGIN: i64 = 1000;

#[derive(Default, Deserialize)]
pub struct Description {
    pub name: String,
    pub signals: Vec<String>,
    pub updates: Vec<String>,
    pub queries: Vec<String>,
    pub properties: Value,
}

#[derive(Clone, Default)]
pub struct Operation {
    pub kind: String,
    pub name: String,
    pub args: Value,
    pub wait: bool,
    pub abandoned: bool,
    pub cancellation: String,
    pub status: String,
    pub cancelled: bool,
    pub executed: usize,
    pub attempts: u64,
    pub target: Value,
    pub duration: i64,
    pub overtakes: Vec<u64>,
}

#[derive(Clone)]
pub struct State {
    pub status: String,
    pub operations: IndexMap<u64, Operation>,
    pub result: Value,
    pub workflow: Value,
    pub handlers: bool,
    pub php_error: Value,
    pub messages: usize,
    pub cancel_requested: bool,
    pub lost: usize,
    pub received: Vec<(String, Value)>,
    pub updates: IndexMap<String, Update>,
    pub queries: IndexMap<String, Value>,
    pub due: Vec<u64>,
}

#[derive(Clone)]
pub struct Update {
    pub name: String,
    pub args: Value,
    pub status: String,
    pub result: Value,
}

#[derive(Deserialize)]
struct Report {
    commands: Vec<Value>,
    workflow: Option<Value>,
    handlers: bool,
    error: Value,
    results: IndexMap<u64, Option<Vec<Value>>>,
    types: IndexMap<u64, Option<String>>,
}

pub struct Host {
    process: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    deadline: Instant,
    worker: Option<u32>,
    task_start: Duration,
    pub(crate) replay: Option<VecDeque<Value>>,
    directory: PathBuf,
    arguments: Arguments,
    pub description: Description,
    pub state: State,
    pub defaults: HashMap<u64, Option<Vec<Value>>>,
    pub queries: Vec<Call>,
    pub types: HashMap<u64, Option<String>>,
}

impl State {
    pub(crate) fn has_started_child(&self, child: u64) -> bool {
        self.operations.values().any(|start| start.kind == "childStart" && start.status == "completed" && start.args == json!([child]))
    }

    pub(crate) fn is_left_open(&self, id: u64) -> bool {
        let operation = &self.operations[&id];

        operation.status == OPEN && operation.kind != "timer" && !(operation.abandoned && self.has_started_child(id))
    }

    fn new(workflow: Value) -> Self {
        Self {
            status: "new".into(),
            operations: IndexMap::new(),
            result: Value::Null,
            workflow,
            handlers: true,
            php_error: Value::Null,
            messages: 0,
            cancel_requested: false,
            lost: 0,
            received: vec![],
            updates: IndexMap::new(),
            queries: IndexMap::new(),
            due: vec![],
        }
    }

    pub fn is_closed(&self) -> bool {
        !matches!(self.status.as_str(), "new" | "running")
    }

    fn open_timers(&self) -> impl Iterator<Item = (u64, &Operation)> {
        self.operations.iter().filter(|(_, operation)| operation.kind == "timer" && operation.status == OPEN).map(|(id, timer)| (*id, timer))
    }

    pub fn is_too_early(&self, events: &[Value], id: u64) -> bool {
        let timer = &self.operations[&id];
        let fires_first = |(other, earlier): (u64, &Operation)| if other < id { earlier.duration <= timer.duration } else { earlier.overtakes.contains(&id) };

        timer.kind == "timer" && self.open_timers().any(|other| fires_first(other) && other.0 != id && !is_answered(events, other.0))
    }
}

impl Host {
    pub fn start(project: &Path, class: &str, arguments: Arguments) -> Result<Self> {
        Self::start_with_flags(project, class, arguments, &Flags::default())
    }

    pub(crate) fn start_with_flags(project: &Path, class: &str, arguments: Arguments, flags: &Flags) -> Result<Self> {
        let directory = children::directory("host")?;
        let spawned = spawn(&directory, project, class, flags);
        let (mut process, reports) = spawned.inspect_err(|_| children::remove(&directory))?;
        let input = process.stdin.take().ok_or_else(|| Error::Project("The worker has no input.".into()))?;
        let output = BufReader::new(reports);
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(std::result::Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });

        let mut host = Self {
            process,
            input,
            lines,
            deadline: Instant::now() + TASK_WALL_TIMEOUT,
            worker: None,
            task_start: Duration::ZERO,
            replay: None,
            directory,
            arguments,
            description: Description::default(),
            state: State::new(Value::Null),
            defaults: HashMap::new(),
            queries: vec![],
            types: HashMap::new(),
        };
        host.description = serde_json::from_value(host.read()?).map_err(incorrect)?;
        host.state = State::new(host.description.properties.clone());
        host.wait_until_ready()?;

        Ok(host)
    }

    pub(crate) fn resident(&self) -> u64 {
        children::memory(self.process.id()) + self.worker.map_or(0, children::memory)
    }

    pub fn restart(&mut self) -> Result<()> {
        self.state = State::new(self.description.properties.clone());
        self.defaults.clear();
        self.types.clear();
        self.write(&json!([]))?;
        self.wait_until_ready()
    }

    fn wait_until_ready(&mut self) -> Result<()> {
        self.deadline = Instant::now() + TASK_WALL_TIMEOUT;
        self.worker = None;
        match self.read()? {
            Value::Array(items) if items.len() == 1 && items[0].is_u64() => {
                self.worker = items[0].as_u64().and_then(|pid| u32::try_from(pid).ok());
                Ok(())
            }
            other => Err(Error::Project(format!("The worker sends {other} instead of the ready mark."))),
        }
    }

    pub fn deliver(&mut self, events: &[Value]) -> Result<Vec<Value>> {
        self.deadline = Instant::now() + TASK_WALL_TIMEOUT;
        self.task_start = self.worker.and_then(cpu_time).unwrap_or_default();
        let messages = events.iter().map(|event| self.receive(event)).collect();
        self.state.status = "running".into();
        let mut frames = vec![];
        let mut pipeline = VecDeque::new();
        self.flush(messages, &mut frames, &mut pipeline)?;
        while let Some(command) = pipeline.pop_front() {
            if self.state.is_closed() {
                break;
            }
            self.handle(&command, &mut frames, &mut pipeline)?;
        }

        if self.replay.take().is_some_and(|values| !values.is_empty()) {
            return Err(Error::Project("The replay has fewer side effects than the original task.".into()));
        }
        self.state.queries = self.answers()?;
        Ok(frames)
    }

    fn answers(&mut self) -> Result<IndexMap<String, Value>> {
        let mut answers = IndexMap::new();
        if self.state.status == "stuck" {
            return Ok(answers);
        }
        for call in self.queries.clone() {
            self.write(&json!({ "query": { "name": call.name, "args": call.arguments.clone().unwrap_or_default() } }))?;
            let answer = self.read()?;
            if let Some(result) = answer["query"].get("result") {
                answers.insert(label(&call), result.clone());
            }
            if self.state.php_error.is_null() {
                self.state.php_error = answer["error"].clone();
            }
        }

        Ok(answers)
    }

    pub fn lose(&mut self, id: u64) {
        if let Some(operation) = self.state.operations.get_mut(&id) {
            operation.executed += 1;
        }
        self.state.lost += 1;
    }

    fn receive(&mut self, event: &Value) -> Value {
        let named = |event: &Value| event["message"].as_object().and_then(|message| message.iter().next()).map(|(name, args)| (name.clone(), args.clone()));
        match event["event"].as_str().unwrap_or_default() {
            "start" => {
                let tuples = self.arguments.tuples();
                let args = match &event["arguments"] {
                    Value::Array(values) => values.as_slice(),
                    name => tuples.into_iter().find(|(tuple, _)| *tuple == name.as_str()).map_or(&[][..], |(_, args)| args),
                };
                json!({ "message": "start", "name": self.description.name, "args": args, "old": event["old"] == true })
            }
            "cancel" => {
                self.state.cancel_requested = true;
                json!({ "message": "cancel" })
            }
            kind @ ("signal" | "update") => {
                let (name, args) = named(event).unwrap_or_default();
                self.state.messages += 1;
                self.state.received.push((name.clone(), args.clone()));
                if kind == "signal" {
                    return json!({ "message": "signal", "name": name, "args": args });
                }
                let update = Update { name: name.clone(), args: args.clone(), status: "received".into(), result: Value::Null };
                self.state.updates.insert(event["update"].as_str().unwrap_or_default().into(), update);
                json!({ "message": "update", "name": name, "args": args, "update": event["update"] })
            }
            _ => self.reply(event),
        }
    }

    fn reply(&mut self, event: &Value) -> Value {
        let id = event["id"].as_u64().unwrap_or_default();
        let ok = event["ok"] == json!(true);
        let mut kind = String::new();
        if let Some(operation) = self.state.operations.get_mut(&id) {
            operation.status = if ok { "completed" } else { "failed" }.into();
            operation.executed += usize::from(ok);
            kind.clone_from(&operation.kind);
        }
        self.state.due.retain(|due| *due != id);
        if !ok {
            return json!({ "message": "error", "id": id, "error": event["error"] });
        }
        if kind == "childStart" {
            return json!({ "message": "child", "id": id, "child": format!("child-{}", id - 1) });
        }
        if kind == "nexusStart" {
            return json!({ "message": "started", "id": id, "value": event["value"] });
        }
        if kind == "timer" {
            return json!({ "message": "empty", "id": id });
        }

        json!({ "message": "value", "id": id, "value": event["value"] })
    }

    fn flush(&mut self, messages: Vec<Value>, frames: &mut Vec<Value>, pipeline: &mut VecDeque<Value>) -> Result<()> {
        self.write(&json!({ "messages": messages, "replay": self.replay.is_some(), "newTask": frames.is_empty() }))?;
        let line = self.read()?;
        if line.is_array() {
            return Err(process_exit::stopped());
        }
        let mut report: Report = serde_json::from_value(line).map_err(incorrect)?;
        if let Some(values) = &mut self.replay {
            for command in report.commands.iter_mut().filter(|c| c["command"] == "SideEffect") {
                command["value"] = values.pop_front().ok_or_else(|| Error::Project("The replay has more side effects than the original task.".into()))?;
            }
        }
        if let Some(workflow) = report.workflow {
            self.state.workflow = workflow;
        }
        self.state.handlers = report.handlers;
        if self.state.php_error.is_null() {
            self.state.php_error = report.error;
        }
        self.defaults.extend(report.results);
        self.types.extend(report.types);
        let sent = report.commands.iter().map(|command| {
            let mut sent = command.clone();
            if let Some(fields) = sent.as_object_mut() {
                fields.shift_remove("attempts");
            }
            sent
        });
        frames.push(sent.collect());
        pipeline.extend(report.commands);

        Ok(())
    }

    fn handle(&mut self, command: &Value, frames: &mut Vec<Value>, pipeline: &mut VecDeque<Value>) -> Result<()> {
        let id = command["id"].as_u64().unwrap_or_default();
        let Ok(name) = CommandName::deserialize(&command["command"]) else {
            return Err(Error::Project(format!("The run engine does not run the command {}.", command["command"].as_str().unwrap_or_default())));
        };
        match name {
            CommandName::ExecuteActivity => self.track(id, "activity", command, &command["args"]),
            CommandName::ExecuteLocalActivity => self.track(id, "localActivity", command, &command["args"]),
            CommandName::NewTimer => {
                let duration = command["seconds"].as_i64().unwrap_or_default() * 1000 + command["milliseconds"].as_i64().unwrap_or_default();
                if duration > 0 {
                    let is_overtaken = |(id, timer): &(u64, &Operation)| is_new(frames, *id) && timer.duration >= duration + TIMER_MARGIN;
                    let overtakes = self.state.open_timers().filter(is_overtaken).map(|(id, _)| id).collect();
                    self.track(id, "timer", command, &command["args"]);
                    if let Some(timer) = self.state.operations.get_mut(&id) {
                        (timer.duration, timer.overtakes) = (duration, overtakes);
                    }
                } else if duration == 0 {
                    self.flush(vec![json!({ "message": "empty", "id": id })], frames, pipeline)?;
                } else {
                    let message = format!("negative duration provided {}", go_duration(duration));
                    let error = json!({ "class": "ApplicationFailure", "message": message, "previous": null });
                    self.flush(vec![json!({ "message": "error", "id": id, "error": error })], frames, pipeline)?;
                }
            }
            CommandName::ExecuteChildWorkflow => self.track(id, "child", command, &command["args"]),
            CommandName::SignalExternalWorkflow => {
                let child = command["workflow"].as_str().and_then(|workflow| workflow.strip_prefix("child-")?.parse::<u64>().ok());
                let target = match child.and_then(|child| self.state.operations.get(&child)) {
                    Some(child) => json!({ "child": child.name }),
                    None => json!({ "workflow": command["workflow"] }),
                };
                self.track(id, "childSignal", command, &command["args"]);
                if let Some(signal) = self.state.operations.get_mut(&id) {
                    signal.target = target;
                }
            }
            CommandName::CancelExternalWorkflow => self.track(id, "externalCancel", command, &Value::Null),
            CommandName::GetChildWorkflowExecution => self.track(id, "childStart", command, &json!([command["child"]])),
            CommandName::ExecuteNexusOperation => self.track(id, "nexus", command, &command["args"]),
            CommandName::GetNexusOperationStarted => self.track(id, "nexusStart", command, &json!([command["start"]])),
            CommandName::SideEffect => self.flush(vec![json!({ "message": "value", "id": id, "value": command["value"] })], frames, pipeline)?,
            CommandName::Cancel => self.cancel(id, command, frames, pipeline)?,
            CommandName::CompleteWorkflow => match command.get("failure") {
                Some(failure) if failure["class"] == "CanceledFailure" => self.end("cancelled", failure),
                Some(failure) => self.end("failed", failure),
                None => self.end("completed", &command["result"]),
            },
            CommandName::ContinueAsNew => self.end("continued", &command["args"]),
            CommandName::Panic => self.end("stuck", &command["failure"]),
            CommandName::UndefinedResponse => self.end("stuck", &Value::Null),
            CommandName::UpdateValidated => self.settle(command, "accepted", "rejected"),
            CommandName::UpdateCompleted => self.settle(command, "completed", "failed"),
            CommandName::Ack | CommandName::UpsertWorkflowSearchAttributes | CommandName::UpsertWorkflowTypedSearchAttributes | CommandName::UpsertMemo => {}
        }

        Ok(())
    }

    fn track(&mut self, id: u64, kind: &str, command: &Value, args: &Value) {
        let operation = Operation {
            kind: kind.into(),
            name: command["name"].as_str().unwrap_or_default().into(),
            args: if args.is_null() { json!([]) } else { args.clone() },
            wait: command["wait"] == json!(true),
            abandoned: command["abandoned"] == json!(true),
            cancellation: command["cancellation"].as_str().unwrap_or_default().into(),
            status: OPEN.into(),
            cancelled: false,
            executed: 0,
            attempts: command["attempts"].as_u64().unwrap_or_default(),
            target: Value::Null,
            ..Operation::default()
        };
        self.state.operations.insert(id, operation);
    }

    fn cancel(&mut self, id: u64, command: &Value, frames: &mut Vec<Value>, pipeline: &mut VecDeque<Value>) -> Result<()> {
        let mut messages = vec![];
        for target in command["ids"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            let Some(operation) = self.state.operations.get_mut(&target).filter(|operation| operation.status == OPEN && !operation.cancelled) else {
                continue;
            };
            if matches!(operation.kind.as_str(), "nexusStart" | "childStart" | "childSignal" | "externalCancel") {
                continue;
            }
            if operation.kind == "nexus" {
                messages.extend(self.cancel_nexus(target, frames));
                continue;
            }
            operation.cancelled = true;
            if operation.kind == "child" {
                if is_new(frames, target) {
                    operation.status = "cancelled".into();
                    if let Some(start) = self.state.operations.get_mut(&(target + 1)) {
                        start.status = "cancelled".into();
                    }
                }
                continue;
            }
            if !operation.wait {
                operation.status = "cancelled".into();
                messages.push(json!({
                    "message": "error",
                    "id": target,
                    "error": { "class": "CanceledFailure", "message": "canceled", "previous": null },
                }));
            }
        }
        messages.push(json!({ "message": "value", "id": id, "value": null }));

        self.flush(messages, frames, pipeline)
    }

    fn cancel_nexus(&mut self, id: u64, frames: &[Value]) -> Vec<Value> {
        let cancellation = self.state.operations[&id].cancellation.clone();
        if cancellation != "Abandon" && !is_new(frames, id) {
            self.state.operations[&id].cancelled = true;
            if cancellation == "TryCancel" {
                self.state.due.push(id);
            }
            return vec![];
        }
        let mut messages = vec![];
        for event in both(&self.state, &[], canceled(id)) {
            if let Some(operation) = event["id"].as_u64().and_then(|id| self.state.operations.get_mut(&id)) {
                operation.status = "cancelled".into();
                operation.cancelled = true;
            }
            if cancellation != "Abandon" {
                messages.push(json!({ "message": "error", "id": event["id"], "error": event["error"] }));
            }
        }

        messages
    }

    fn settle(&mut self, command: &Value, success: &str, failure: &str) {
        if let Some(update) = command["update"].as_str().and_then(|id| self.state.updates.get_mut(id)) {
            let failed = command.get("failure").is_some();
            update.status = if failed { failure } else { success }.into();
            update.result = if failed { Value::Null } else { command["result"].clone() };
        }
    }

    fn end(&mut self, status: &str, result: &Value) {
        self.state.status = status.into();
        self.state.result = result.clone();
    }

    fn within_cpu_limit(&self) -> bool {
        self.worker.and_then(cpu_time).is_none_or(|time| time.saturating_sub(self.task_start) <= TASK_CPU)
    }

    fn write(&mut self, messages: &Value) -> Result<()> {
        Ok(writeln!(self.input, "{messages}")?)
    }

    fn read(&mut self) -> Result<Value> {
        let line = loop {
            let line = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or(RecvTimeoutError::Timeout)
                .and_then(|left| self.lines.recv_timeout(left.min(CPU_CHECK)));
            match line {
                Err(RecvTimeoutError::Timeout) if Instant::now() < self.deadline && self.within_cpu_limit() => {}
                line => break line,
            }
        };
        match line {
            Ok(line) => {
                let value: Value = serde_json::from_str(&line).map_err(incorrect)?;
                match value.get("refusal").and_then(Value::as_str) {
                    Some(refusal) => Err(Error::Project(refusal.into())),
                    None => Ok(value),
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                children::kill(&mut self.process);
                Err(Error::Project("The workflow task does not end.".into()))
            }
            Err(RecvTimeoutError::Disconnected) => {
                let errors = std::fs::read_to_string(self.directory.join(ERRORS)).unwrap_or_default();
                match errors.trim() {
                    "" => Err(process_exit::stopped()),
                    errors => Err(Error::Project(format!("The worker stops: {errors}"))),
                }
            }
        }
    }
}

pub(crate) fn canceled(id: u64) -> Value {
    json!({ "event": "reply", "id": id, "ok": false, "error": { "class": "CanceledFailure", "message": "canceled", "previous": null } })
}

pub(crate) fn both(state: &State, events: &[Value], reply: Value) -> Vec<Value> {
    let id = reply["id"].as_u64().unwrap_or_default();
    if reply["ok"] == json!(false) && state.operations.get(&id).is_some_and(|operation| operation.kind == "childStart") {
        return vec![json!({ "event": "reply", "id": id - 1, "ok": false, "error": reply["error"] }), reply];
    }
    let start = id + 1;
    let Some(operation) = state.operations.get(&start).filter(|operation| operation.status == OPEN) else {
        return vec![reply];
    };
    if !matches!(operation.kind.as_str(), "nexusStart" | "childStart") || events.iter().any(|event| event["event"] == "reply" && event["id"] == json!(start)) {
        return vec![reply];
    }
    if operation.kind == "childStart" {
        return vec![json!({ "event": "reply", "id": start, "ok": true, "value": null }), reply];
    }
    let mut started = reply.clone();
    started["id"] = json!(start);
    if reply["ok"] == json!(true) {
        started["value"] = json!({ "async": false, "token": "" });
    }

    vec![started, reply]
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "null");
        children::end(&mut self.process);
        children::remove(&self.directory);
    }
}

fn spawn(directory: &Path, project: &Path, class: &str, flags: &Flags) -> Result<(Child, PipeReader)> {
    std::fs::write(directory.join("worker.php"), WORKER)?;
    std::fs::write(directory.join("FrameReader.php"), FRAME_READER)?;
    let (reports, writer) = std::io::pipe()?;
    let descriptor = writer.as_raw_fd();
    let mut command = Command::new("php");
    command
        .args(["-n", "-d", "display_errors=stderr", "-d", "opcache.enable_cli=1"])
        .arg(directory.join("worker.php"))
        .arg(project)
        .arg(class)
        .arg(json!({ "flags": flags }).to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(File::create(directory.join(ERRORS))?);
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(descriptor, REPORTS) == -1 || libc::fcntl(REPORTS, libc::F_SETFD, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let process = children::spawn(&mut command).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            Error::Project(format!("The tool needs PHP to run the workflow code, but the program php is not on PATH. {}", INSTALL_PHP.text()))
        }
        _ => error.into(),
    })?;
    drop(writer);

    Ok((process, reports))
}

#[cfg(target_os = "macos")]
pub(crate) fn cpu_time(pid: u32) -> Option<Duration> {
    #[repr(C)]
    struct Timebase {
        numer: u32,
        denom: u32,
    }
    unsafe extern "C" {
        fn mach_timebase_info(info: *mut Timebase) -> i32;
    }
    let mut usage: libc::rusage_info_v0 = unsafe { std::mem::zeroed() };
    let mut timebase = Timebase { numer: 0, denom: 0 };
    let read = unsafe {
        libc::proc_pid_rusage(i32::try_from(pid).ok()?, libc::RUSAGE_INFO_V0, (&raw mut usage).cast()) == 0 && mach_timebase_info(&raw mut timebase) == 0
    };
    let ticks = u128::from(usage.ri_user_time + usage.ri_system_time) * u128::from(timebase.numer) / u128::from(timebase.denom.max(1));
    read.then(|| Duration::from_nanos(u64::try_from(ticks).unwrap_or(u64::MAX)))
}

#[cfg(target_os = "linux")]
pub(crate) fn cpu_time(pid: u32) -> Option<Duration> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ticks = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    let rate = u64::try_from(unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).ok().filter(|rate| *rate > 0)?;
    Some(Duration::from_nanos(ticks.saturating_mul(1_000_000_000) / rate))
}

fn is_new(frames: &[Value], id: u64) -> bool {
    frames.iter().flat_map(|frame| frame.as_array().into_iter().flatten()).any(|command| command["id"] == json!(id))
}

pub fn is_answered(events: &[Value], id: u64) -> bool {
    events.iter().any(|event| event["event"] == "reply" && event["id"] == json!(id))
}

fn go_duration(milliseconds: i64) -> String {
    let sign = if milliseconds < 0 { "-" } else { "" };
    let total = milliseconds.unsigned_abs();
    if total < 1000 {
        return format!("{sign}{total}ms");
    }
    let fraction = format!("{:03}", total % 1000);
    let fraction = fraction.trim_end_matches('0');
    let seconds = if fraction.is_empty() { format!("{}s", total / 1000 % 60) } else { format!("{}.{fraction}s", total / 1000 % 60) };
    match (total / 3_600_000, total / 60_000 % 60) {
        (0, 0) => format!("{sign}{seconds}"),
        (0, minutes) => format!("{sign}{minutes}m{seconds}"),
        (hours, minutes) => format!("{sign}{hours}h{minutes}m{seconds}"),
    }
}

fn incorrect(error: serde_json::Error) -> Error {
    Error::Project(format!("The worker sends an incorrect line: {error}."))
}

#[cfg(test)]
mod engines {
    use super::*;

    #[test]
    fn side_effect_keeps_the_task_deadline() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php");
        let mut host = Host::start(&project, "App\\Lint\\SideEffectWorkflow", Arguments::List(vec![])).unwrap();
        let mut frames = vec![];
        let mut pipeline = VecDeque::new();
        let start = host.receive(&json!({ "event": "start" }));
        host.flush(vec![start], &mut frames, &mut pipeline).unwrap();
        let effect = pipeline.iter().find(|command| command["command"] == "SideEffect").unwrap().clone();

        host.deadline -= TASK_WALL_TIMEOUT;

        assert_eq!(host.handle(&effect, &mut frames, &mut pipeline), Err(Error::Project("The workflow task does not end.".into())));
    }

    fn loaded(class: &str) -> (Option<Option<Error>>, Option<Error>) {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php");
        let refusal = crate::Project::open(&project).unwrap().workflows().unwrap().get(class).map(|(_, refusal)| refusal.clone());

        (refusal, Host::start(&project, class, Arguments::List(vec![])).err())
    }

    #[test]
    fn class_that_the_tool_accepts_loads_in_php() {
        assert_eq!(loaded("App\\Loading\\PlacedWorkflow"), (Some(None), None));
    }

    #[test]
    fn class_that_the_tool_refuses_is_not_found_in_php() {
        assert_eq!(
            loaded("App\\Loading\\MisplacedWorkflow"),
            (
                Some(Some(Error::Project(
                    "Composer cannot load the class App\\Loading\\MisplacedWorkflow from workflows/Loading/Elsewhere.php. Move the class to workflows/Loading/MisplacedWorkflow.php, or add workflows/Loading/Elsewhere.php to autoload in composer.json.".into()
                ))),
                Some(Error::Project(
                    "The autoloader of the project does not find the class App\\Loading\\MisplacedWorkflow. Check the autoload paths in composer.json.".into()
                ))
            )
        );
    }

    #[test]
    fn worker_declares_the_types_of_the_first_run_before_the_second_run() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php");
        let mut host = Host::start(&project, "App\\Lint\\SideEffectWorkflow", Arguments::List(vec![])).unwrap();
        let mut run = || {
            host.deliver(&[json!({ "event": "start" })]).unwrap();
            host.restart().unwrap();
            std::fs::read_to_string(host.directory.join("types.txt")).unwrap()
        };

        let first = run();
        let second = run();

        assert_eq!((first.is_empty(), second), (false, String::new()));
    }
}
