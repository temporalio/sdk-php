use super::check::Check;
use super::limits::is_limit;
use super::outcome::stopped;
use super::trace::{WithTheLastState, read_json};
use super::{BEFORE_THE_BOUND, HEADER, MEMORY_LIMIT, Model, NO_CHECKER, NO_PROGRESS, SAMPLED_REPORT, TIME_LIMIT, VIEW};
use crate::cache::{self, Stop};
use crate::children::{self, charge, spent};
use crate::error::{Error, Result};
use crate::model::merged;
use crate::model::outcome::GAME_IS_OPEN;
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};
use std::{io, thread};

const OUT_OF_MEMORY_EXIT: i32 = 255;
const CHECKER_ERROR: &str = "\nThis is an error of the model checker. Report it together with the workflow and the options.";
const OUT_OF_MEMORY_ERROR: &str = "java.lang.OutOfMemoryError";
pub(super) const CHECKER_OUTPUT: &str = "checker.json";
const ASSERTION: &str = "The first argument of Assert evaluated to FALSE; the second argument was:\n";
pub(crate) const MEGABYTE: u64 = 1024 * 1024;
const WORKERS: &str = "1";
const SAME_TIME_LIMIT: f64 = 1.1;
const POLL: Duration = Duration::from_millis(5);

pub(crate) struct Finished {
    pub(crate) status: ExitStatus,
    pub(crate) stdout: PathBuf,
    pub(crate) stderr: Vec<u8>,
}

impl Finished {
    pub(crate) fn text(&self) -> String {
        let stdout = std::fs::read(&self.stdout).unwrap_or_default();

        String::from_utf8_lossy(&[stdout.as_slice(), &self.stderr].concat()).trim().to_string()
    }
}

impl Model {
    pub(super) fn run(&self, directory: &Path, check: &Check, arguments: &[String], whole_trace: bool) -> Result<Value> {
        let definition = &check.definition;
        let lines = match check.temporal {
            true => format!("PROPERTY {definition}\n"),
            false => format!("INVARIANT {definition}\n{VIEW}"),
        };
        let output = self.everystate(directory, definition, &lines, &self.name, arguments)?;
        let report = self.report(&output, whole_trace);
        if !arguments.is_empty()
            && report.as_ref().is_some_and(|report| !is_limit(report))
            && let Ok(output) = &output
        {
            std::fs::rename(&output.stdout, directory.join(SAMPLED_REPORT))?;
        }

        report.ok_or_else(|| stopped(check, output.map(|output| output.text()).unwrap_or_default()))
    }

    pub(crate) fn invariant(&self, directory: &Path, module: &str, config: &str, definition: &str) -> Result<Value> {
        let lines = format!("INVARIANT {definition}\n{VIEW}");
        let output = self.everystate(directory, config, &lines, module, &[])?;
        if let Some(report) = self.report(&output, definition != BEFORE_THE_BOUND)
            && (is_limit(&report) || report["status"] == "ok" || (report["status"] == "invariant" && report["name"] == definition))
        {
            return Ok(report);
        }
        Err(Error::Project(output.map(|output| output.text()).unwrap_or_default()))
    }

    pub(super) fn everystate(
        &self,
        directory: &Path,
        name: &str,
        lines: &str,
        module: &str,
        arguments: &[String],
    ) -> io::Result<std::result::Result<Finished, &'static str>> {
        let config = format!("{name}.cfg");
        let specification = if name == GAME_IS_OPEN { "Game_Spec" } else { "Spec" };
        let closes = if self.merged { format!("INVARIANT {}\n", merged::CLOSES) } else { String::new() };
        let text = format!("SPECIFICATION {specification}\n{HEADER}{closes}{lines}");
        std::fs::write(directory.join(&config), &text)?;
        let Some(memory) = self.checker_memory() else {
            return Ok(Err(NO_CHECKER));
        };
        let Some(cache) = &self.cache else {
            return self.checker(directory, &config, module, arguments, memory);
        };
        let key_of = |config: &[u8]| cache::key(directory, module, &[config, arguments.join("\0").as_bytes()]);
        let key = match key_of(text.as_bytes()) {
            Err(error) if error.kind() == io::ErrorKind::TimedOut => return Ok(Err(NO_PROGRESS)),
            key => key?,
        };
        if let Some((output, time)) = cache::read(cache, &key) {
            charge(time);
            let stdout = directory.join(CHECKER_OUTPUT);
            std::fs::write(&stdout, &output.stdout)?;
            return Ok(Ok(Finished { status: output.status, stdout, stderr: output.stderr }));
        }
        let budget = self.budget();
        if budget == Some(Duration::ZERO) {
            return Ok(Err(TIME_LIMIT));
        }
        if let Some(stop) = cache::read_stop(cache, &key).filter(|stop| stop.memory == memory)
            && let Some(status) = [MEMORY_LIMIT, TIME_LIMIT].into_iter().find(|status| *status == stop.status)
            && (status == MEMORY_LIMIT || budget.is_some_and(|budget| budget <= stop.time.mul_f64(SAME_TIME_LIMIT)))
        {
            charge(stop.time);
            return Ok(Err(status));
        }
        let started = spent();
        let output = self.checker(directory, &config, module, arguments, memory)?;
        let time = spent() - started;
        if cache.parent().is_some_and(|output| cache::holds(&output.join(cache::LOCK)))
            && std::fs::read(directory.join(&config)).is_ok_and(|config| key_of(&config).is_ok_and(|again| again == key))
        {
            match &output {
                Ok(output) => {
                    cache::store(cache, &key, &Output { status: output.status, stdout: std::fs::read(&output.stdout)?, stderr: output.stderr.clone() }, time);
                }
                Err(NO_PROGRESS) => {}
                Err(status) => cache::store_stop(cache, &key, &Stop { status: status.to_string(), time, memory }),
            }
        }

        Ok(output)
    }

    pub(super) fn checker(
        &self,
        directory: &Path,
        config: &str,
        module: &str,
        arguments: &[String],
        memory: u64,
    ) -> io::Result<std::result::Result<Finished, &'static str>> {
        let options = ["-json", "-workers", WORKERS, "-config", config, &format!("-Xmx{memory}m")].map(String::from);
        let output = self.start_checker(directory, &[&options[..], arguments, &[format!("{module}.tla")]].concat())?;

        Ok(if output.as_ref().is_ok_and(out_of_memory) { Err(MEMORY_LIMIT) } else { output })
    }

    pub(crate) fn start_checker(&self, directory: &Path, arguments: &[String]) -> io::Result<std::result::Result<Finished, &'static str>> {
        match self.start_once(directory, arguments)? {
            Err(NO_PROGRESS) => self.start_once(directory, arguments),
            output => Ok(output),
        }
    }

    fn start_once(&self, directory: &Path, arguments: &[String]) -> io::Result<std::result::Result<Finished, &'static str>> {
        let budget = self.budget();
        if budget == Some(Duration::ZERO) {
            return Ok(Err(TIME_LIMIT));
        }
        let started = Instant::now();
        let stdout = directory.join(CHECKER_OUTPUT);
        let mut child =
            children::spawn(Command::new("everystate").args(arguments).current_dir(directory).stdout(std::fs::File::create(&stdout)?).stderr(Stdio::piped()))?;
        let stderr = drain(child.stderr.take().expect("piped stderr"));
        let share = self.share();
        let status = loop {
            if let Some((status, used)) = children::reap(&child)? {
                charge(used);
                break status;
            }
            if let Some(used) = children::cpu_time(child.id()) {
                let stop = match budget.is_some_and(|budget| used >= budget) {
                    true => Some(TIME_LIMIT),
                    false if children::memory(child.id()) / MEGABYTE > share => Some(MEMORY_LIMIT),
                    false => children::makes_no_progress(started, used).then_some(NO_PROGRESS),
                };
                if let Some(stop) = stop {
                    if stop != NO_PROGRESS {
                        charge(used);
                    }
                    children::kill(&mut child);
                    return Ok(Err(stop));
                }
            }
            thread::sleep(POLL);
        };

        Ok(Ok(Finished { status, stdout, stderr: stderr.join().expect("stderr reader")? }))
    }

    pub(super) fn report(&self, output: &std::result::Result<Finished, &str>, whole_trace: bool) -> Option<Value> {
        let output = match output {
            Ok(output) => output,
            Err(status) => return Some(json!({ "status": status })),
        };
        if output.status.code() == Some(OUT_OF_MEMORY_EXIT)
            && let Ok(mut report) = read_json::<Value>(&output.stdout)
            && report["status"] == "error"
        {
            report["message"] = json!(format!("{}{CHECKER_ERROR}", report["message"].as_str().unwrap_or_default()));
            return Some(report);
        }

        let mut report: Value = match whole_trace {
            true => read_json(&output.stdout).ok()?,
            false => Value::Object(read_json::<WithTheLastState>(&output.stdout).ok()?.0),
        };
        if report["name"] == merged::CLOSES {
            report["status"] = merged::OPEN.into();
        }

        Some(report)
    }
}

fn out_of_memory(output: &Finished) -> bool {
    let message = || read_json::<Value>(&output.stdout).ok().and_then(|report| report["message"].as_str().map(String::from));

    output.status.code() == Some(OUT_OF_MEMORY_EXIT) && message().is_some_and(|message| message.contains(OUT_OF_MEMORY_ERROR))
}

pub(super) fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut bytes = vec![];
        pipe.read_to_end(&mut bytes).map(|_| bytes)
    })
}

pub(crate) fn model_message(reason: &str) -> String {
    reason.strip_prefix(ASSERTION).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_else(|| reason.into())
}
