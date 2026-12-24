use super::project;
use super::trace::observation;
use serde_json::{Value, json};
use std::fs::File;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

const WORKFLOW_ID: &str = "model";
const TIMEOUT: Duration = Duration::from_secs(300);
const PORTS_BELOW_THE_EPHEMERAL_RANGE: std::ops::Range<u32> = 20000..30000;
const PORTS_PER_PROCESS: u32 = 16;
const TEMPORAL_STARTS: u32 = 3;
const ADDRESS_IN_USE: &str = "address already in use";
const OWN_SERVER_LISTENS: &str = "Temporal Server:";
const LOG_LINES: usize = 20;

static NEXT_PORT: AtomicU32 = AtomicU32::new(0);

pub struct Server {
    directory: PathBuf,
    address: String,
    processes: Vec<Process>,
}

struct Process {
    name: &'static str,
    child: Child,
    log: PathBuf,
}

impl Server {
    pub fn start(class: &str) -> Self {
        let directory = twa::temp_directory("server").unwrap();
        std::fs::create_dir_all(&directory).unwrap();
        let mut server = Self { directory, address: String::new(), processes: vec![] };
        for start in 1..=TEMPORAL_STARTS {
            server.address = format!("127.0.0.1:{}", free_port());
            let ports = [server.address.rsplit_once(':').unwrap().1.to_string(), free_port().to_string(), free_port().to_string()];
            let [port, http, metrics] = ports.each_ref().map(String::as_str);
            let arguments = ["server", "start-dev", "--headless", "--log-level", "error", "--port", port, "--http-port", http, "--metrics-port", metrics];
            server.spawn("temporal", Command::new(binary("temporal")).args(arguments));
            match server.wait(|server| server.printed(OWN_SERVER_LISTENS) && server.temporal(&["operator", "cluster", "health"]) == Ok("SERVING".into())) {
                Ok(()) => break,
                Err(ended) if start < TEMPORAL_STARTS && ended.contains(ADDRESS_IN_USE) => {
                    let _ = server.processes.pop().map(|mut process| process.child.wait());
                }
                Err(ended) => panic!("{ended}"),
            }
        }

        let config = server.directory.join("rr.yaml");
        std::fs::write(&config, server.config(class)).unwrap();
        server.spawn("rr", Command::new(binary("rr")).arg("serve").arg("-c").arg(&config).arg("-w").arg(project()));

        server
    }

    fn config(&self, class: &str) -> String {
        json!({
            "version": "3",
            "rpc": { "listen": format!("unix://{}", self.directory.join("rr.sock").display()) },
            "server": {
                "command": "php recorder.php",
                "env": { "MODEL_WORKFLOW": class, "MODEL_TRACE": self.trace_file() },
            },
            "temporal": { "address": self.address, "activities": { "num_workers": 2 } },
            "logs": { "mode": "none" },
        })
        .to_string()
    }

    fn spawn(&mut self, name: &'static str, command: &mut Command) {
        let log = self.directory.join(format!("{name}.log"));
        let output = File::create(&log).unwrap();
        let child = command.stdout(output.try_clone().unwrap()).stderr(output).spawn().unwrap();
        self.processes.push(Process { name, child, log });
    }

    fn wait_for(&self, condition: impl Fn(&Self) -> bool) {
        if let Err(ended) = self.wait(condition) {
            panic!("{ended}");
        }
    }

    fn wait(&self, condition: impl Fn(&Self) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + TIMEOUT;
        while !condition(self) {
            if let Some(ended) = self.ended() {
                return Err(ended);
            }
            assert!(Instant::now() < deadline, "The server did not reach the condition: {:?}", self.records());
            sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn ended(&self) -> Option<String> {
        self.processes.iter().find_map(|process| {
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
            let waited = unsafe { libc::waitid(libc::P_PID, process.child.id(), &raw mut info, options) } == 0;
            if !waited || unsafe { info.si_pid() } == 0 {
                return None;
            }
            let output = std::fs::read_to_string(&process.log).unwrap_or_default();
            let lines: Vec<&str> = output.lines().collect();
            let last = lines[lines.len().saturating_sub(LOG_LINES)..].join("\n");
            Some(format!("{} ended with the status {}:\n{last}", process.name, unsafe { info.si_status() }))
        })
    }

    fn printed(&self, text: &str) -> bool {
        self.processes.iter().any(|process| std::fs::read_to_string(&process.log).unwrap_or_default().contains(text))
    }

    fn temporal(&self, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new(binary("temporal")).args(arguments).args(["--address", &self.address]).output().unwrap();
        let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap().trim().to_string();

        if output.status.success() { Ok(text) } else { Err(text) }
    }

    pub fn run(&self, name: &str, arguments: &[Value]) {
        self.wait_for(|server| server.send(&["start", "--task-queue", "model", "--type", name, "--task-timeout", "2m"], arguments).is_ok());
    }

    pub fn signal(&self, name: &str, arguments: &[Value]) {
        self.send(&["signal", "--name", name], arguments).unwrap();
    }

    pub fn update(&self, name: &str, arguments: &[Value], id: &str) -> bool {
        self.send(&["update", "execute", "--name", name, "--update-id", id], arguments).is_ok()
    }

    pub fn cancel(&self) {
        self.send(&["cancel"], &[]).unwrap();
    }

    fn send(&self, command: &[&str], arguments: &[Value]) -> Result<String, String> {
        let inputs: Vec<_> = arguments.iter().map(Value::to_string).collect();
        let inputs = inputs.iter().flat_map(|input| ["--input", input]);
        let command = ["workflow"].into_iter().chain(command.iter().copied()).chain(["--workflow-id", WORKFLOW_ID]);
        self.temporal(&command.chain(inputs).collect::<Vec<_>>())
    }

    pub fn wait_for_command(&self, name: &str) {
        self.wait_for(|server| server.sent(name));
    }

    pub fn trace(&self) -> Vec<Value> {
        self.wait_for_command("CompleteWorkflow");
        self.wait_for(|server| !server.is_running());
        let mut steps: Vec<(Value, Vec<Value>)> = vec![];
        let mut answered_at_once = vec![];
        for record in self.records() {
            let events = record["events"].as_array().unwrap();
            if events.iter().any(|event| answered_at_once.contains(&event["id"])) {
                steps.last_mut().unwrap().1.push(record["commands"].clone());
            } else {
                steps.push((record["events"].clone(), vec![record["commands"].clone()]));
            }
            let commands = record["commands"].as_array().unwrap().iter();
            answered_at_once.extend(
                commands.filter(|command| ["Cancel", "SideEffect"].contains(&command["command"].as_str().unwrap())).map(|command| command["id"].clone()),
            );
        }

        [json!({ "state": { "batch": [] } })].into_iter().chain(steps.iter().map(|(events, frames)| observation(events, frames))).collect()
    }

    pub fn history(&self) -> Value {
        self.wait_for(|server| !server.is_running());
        let history = self.temporal(&["workflow", "show", "--workflow-id", WORKFLOW_ID, "--output", "json"]).unwrap();

        anonymous(serde_json::from_str(&history).unwrap())
    }

    fn is_running(&self) -> bool {
        let description = self.temporal(&["workflow", "describe", "--workflow-id", WORKFLOW_ID, "--output", "json"]).unwrap();
        let description: Value = serde_json::from_str(&description).unwrap();

        description["workflowExecutionInfo"]["status"] == "WORKFLOW_EXECUTION_STATUS_RUNNING"
    }

    fn sent(&self, name: &str) -> bool {
        self.records().iter().any(|record| record["commands"].as_array().unwrap().iter().any(|command| command["command"] == name))
    }

    fn records(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(self.trace_file()).unwrap_or_default();

        text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    fn trace_file(&self) -> PathBuf {
        self.directory.join("trace.jsonl")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        for process in self.processes.iter_mut().rev() {
            if let Ok(pid) = i32::try_from(process.child.id()) {
                unsafe { libc::kill(pid, libc::SIGTERM) };
            }
            let _ = process.child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn binary(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)
}

fn free_port() -> u16 {
    loop {
        let offset = std::process::id() * PORTS_PER_PROCESS + NEXT_PORT.fetch_add(1, Ordering::Relaxed);
        let port = u16::try_from(PORTS_BELOW_THE_EPHEMERAL_RANGE.start + offset % PORTS_BELOW_THE_EPHEMERAL_RANGE.len() as u32).unwrap();
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

fn anonymous(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(name, _)| !["identity", "stackTrace", "taskQueue"].contains(&name.as_str()))
            .map(|(name, item)| (name, anonymous(item)))
            .collect(),
        Value::Array(items) => items.into_iter().map(anonymous).collect(),
        other => other,
    }
}
