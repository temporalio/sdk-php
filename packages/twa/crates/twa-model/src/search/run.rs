use super::answer::{Answer, Reason};
use super::module::{BOUND, FOUND, LARGE};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Result};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

const LIMITED: &str = "ulimit -t \"$0\" && exec \"$@\"";
const NO_SECONDS_LEFT: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graph {
    Full,
    Reduced,
}

impl Graph {
    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Reduced => "reduced",
        }
    }
}

pub enum Event {
    Large,
    Found(String),
    End { graph: Graph, report: Option<String>, bounds: BTreeSet<String> },
}

pub struct Run(Child);

impl Run {
    pub fn start(
        checker: &Path,
        folder: &Path,
        graph: Graph,
        (file, config): (&str, &str),
        (seconds, megabytes): (u64, u64),
        events: Sender<Event>,
    ) -> Result<Self> {
        let mut command = Command::new("sh");
        command.args(["-c", LIMITED, &seconds.to_string()]).arg(checker);
        command.args(["-json", "-deadlock", "-workers", "1", &format!("-Xmx{megabytes}m"), "-config", config, file]);
        let mut child = command.current_dir(folder.join(graph.name())).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let output = child.stdout.take().expect("a pipe");
        thread::spawn(move || read(graph, output, &events));

        Ok(Self(child))
    }

    pub fn answer(&mut self, report: Option<String>, bounds: BTreeSet<String>) -> Result<Answer> {
        let Some(report) = report else {
            let status = self.0.wait()?;
            return Ok(Answer::Unknown(if status.signal() == Some(NO_SECONDS_LEFT) { Reason::Seconds } else { Reason::Error(status.to_string()) }));
        };

        Ok(Answer::of(&report, bounds))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn read(graph: Graph, output: impl Read, events: &Sender<Event>) {
    let (mut bounds, mut report) = (BTreeSet::new(), None);
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        match line.trim_matches('"') {
            LARGE => _ = events.send(Event::Large),
            _ if line.starts_with('{') => report = Some(line),
            text => match text.strip_prefix(FOUND) {
                Some(name) => _ = events.send(Event::Found(name.into())),
                None => bounds.extend(text.strip_prefix(BOUND).map(|bound| bound.replace("\\\\", "\\"))),
            },
        }
    }
    _ = events.send(Event::End { graph, report, bounds });
}
