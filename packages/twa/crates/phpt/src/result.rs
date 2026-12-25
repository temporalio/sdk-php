use crate::library::Shelf;
use crate::marks::{agrees, begins, first_difference};
use crate::phpt::{Expected, normal};
use interpreter::Report;
use interpreter::host::Library;
use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{LazyLock, Mutex};
use std::thread::{Builder, ThreadId};
use std::time::Duration;

const STACK: usize = 256 << 20;
const TIME: Duration = Duration::from_secs(2);
const LIMIT: &str = "Limit";

static PANICS: LazyLock<Mutex<HashMap<ThreadId, String>>> = LazyLock::new(Mutex::default);

pub enum Outcome {
    Equal,
    Unknown { line: u32, kind: String, reason: String, begins: bool },
    Wrong { line: usize, expected: String, printed: String },
    Limit(String),
    Panic(String),
}

pub fn record_panics() {
    std::panic::set_hook(Box::new(|panic| {
        PANICS.lock().unwrap().insert(std::thread::current().id(), panic.to_string().replace('\n', " "));
    }));
}

pub type Front = fn(&[u8], &str, &dyn Library) -> Report;

pub fn run(front: Front, code: Vec<u8>, path: String, expected: &Expected) -> Outcome {
    let report = match reported(front, code, path) {
        Ok(report) => report,
        Err(outcome) => return outcome,
    };

    match report.unknown {
        Some(unknown) if unknown.kind == LIMIT => Outcome::Limit(unknown.reason),
        Some(unknown) => Outcome::Unknown { line: unknown.line, kind: unknown.kind, reason: unknown.reason, begins: begins(expected, &report.printed) },
        None => compared(expected, &report.printed),
    }
}

pub fn reported(front: Front, code: Vec<u8>, path: String) -> Result<Report, Outcome> {
    let (sender, receiver) = channel();
    let thread = Builder::new().stack_size(STACK).spawn(move || sender.send(front(&code, &path, &Shelf::new()))).unwrap();
    let id = thread.thread().id();
    match receiver.recv_timeout(TIME) {
        Ok(report) => Ok(report),
        Err(RecvTimeoutError::Timeout) => Err(Outcome::Limit(format!("{} s", TIME.as_secs()))),
        Err(RecvTimeoutError::Disconnected) => {
            thread.join().ok();
            Err(Outcome::Panic(PANICS.lock().unwrap().remove(&id).unwrap_or_default()))
        }
    }
}

pub fn compared(expected: &Expected, printed: &[u8]) -> Outcome {
    let printed = normal(printed);
    if agrees(expected, &printed) {
        return Outcome::Equal;
    }
    let (line, expected, printed) = first_difference(expected, &printed);

    Outcome::Wrong { line, expected, printed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interpreter::value::Unknown;

    fn line(front: Front) -> String {
        let outcome = run(front, vec![], "/a.php".into(), &Expected::Text(b"a\nb".to_vec()));

        crate::table::lines(&[crate::table::Row { path: "a.phpt".into(), outcome }])
    }

    #[test]
    fn output_that_agrees_is_equal() {
        assert_eq!(line(|_, _, _| Report { printed: b"a\r\nb\n".to_vec(), unknown: None }), "equal\ta.phpt\n");
    }

    #[test]
    fn output_that_differs_is_wrong_with_the_first_different_line() {
        assert_eq!(line(|_, _, _| Report { printed: b"a\nc\nd".to_vec(), unknown: None }), "wrong\ta.phpt\tline 2 of the output\texpected: b\tprinted: c\n");
    }

    #[test]
    fn unknown_place_has_its_line_kind_and_reason() {
        let front = |_: &[u8], _: &str, _: &dyn Library| Report {
            printed: b"a\n".to_vec(),
            unknown: Some(Unknown { line: 3, kind: "Yield".into(), reason: "r".into() }),
        };

        assert_eq!(line(front), "unknown\ta.phpt:3\tYield\tr\n");
    }

    #[test]
    fn unknown_place_after_wrong_text_says_so() {
        let front = |_: &[u8], _: &str, _: &dyn Library| Report {
            printed: b"x\n".to_vec(),
            unknown: Some(Unknown { line: 3, kind: "Yield".into(), reason: "r".into() }),
        };

        assert_eq!(line(front), "unknown\ta.phpt:3\tYield\tr\tthe text before this place is wrong\n");
    }

    #[test]
    fn limit_of_the_front_is_a_limit() {
        let front =
            |_: &[u8], _: &str, _: &dyn Library| Report { printed: vec![], unknown: Some(Unknown { line: 3, kind: "Limit".into(), reason: "steps".into() }) };

        assert_eq!(line(front), "limit\ta.phpt\tsteps\n");
    }

    #[test]
    fn front_that_does_not_end_is_a_limit() {
        let front = |_: &[u8], _: &str, _: &dyn Library| loop {
            std::thread::park();
        };

        assert_eq!(line(front), "limit\ta.phpt\t2 s\n");
    }

    #[test]
    fn panic_of_the_front_is_a_panic() {
        assert_eq!(line(|_, _, _| panic!("defect")), "panic\ta.phpt\t\n");
    }
}
