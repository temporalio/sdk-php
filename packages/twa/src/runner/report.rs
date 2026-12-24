use super::reader::Op;
use super::{Results, RuleFile, Test};
use crate::model::{Classed, Outcome};
use crate::options::ModelOptions;
use crate::report::{block, escaped, verdict};
use crate::rules::Verdict;
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct Report {
    pub(super) project: PathBuf,
    pub(super) output: PathBuf,
    pub(super) files: Vec<RuleFile>,
    pub(super) results: Results,
    pub(super) statuses: Vec<Vec<(Status, Vec<usize>)>>,
    pub(super) shown: Vec<Vec<ModelOptions>>,
    pub(super) seconds: f64,
}

pub(super) enum Status {
    Passed,
    Failed(usize),
    Error(String),
}

impl Report {
    pub(super) fn tests(&self) -> impl Iterator<Item = (&RuleFile, usize, &Test, &Status, &Vec<usize>)> {
        self.files.iter().enumerate().flat_map(move |(file, item)| {
            item.tests.iter().zip(&self.statuses[file]).map(move |(test, (status, executed))| (item, file, test, status, executed))
        })
    }

    pub(super) fn count(&self) -> [usize; 3] {
        let mut counts = [0; 3];
        for (.., status, _) in self.tests() {
            counts[match status {
                Status::Passed => 0,
                Status::Failed(..) => 1,
                Status::Error(_) => 2,
            }] += 1;
        }
        counts
    }

    pub(super) fn repeat_path(&self, number: usize) -> PathBuf {
        self.output.join(format!("test-{}", number + 1))
    }

    fn failure(&self, item: &RuleFile, file: usize, index: usize, number: usize) -> Vec<String> {
        let mut lines = vec![format!("  {}:{}", item.path.display(), item.assertions[index].line)];
        for outcome in self.results[file][index].iter().flatten().filter(|outcome| !outcome.passed) {
            lines.extend(block(outcome, &verdict(outcome), &self.shown[file][index]));
        }
        let repeat = self.repeat_path(number);
        let arguments = [
            self.project.display().to_string(),
            item.assertions[index].class.clone(),
            repeat.display().to_string(),
            repeat.with_extension("json").display().to_string(),
        ];
        lines.push(format!("  Repeat the check: twa check --text {}", arguments.map(|argument| format!("'{}'", argument.replace('\'', "'\\''"))).join(" ")));
        lines.iter().map(|line| escaped(line)).collect()
    }

    pub fn passed(&self) -> bool {
        self.count()[0] == self.tests().count()
    }

    pub fn exit_code(&self) -> u8 {
        let mut code = 0;
        for (_, file, _, status, _) in self.tests() {
            match status {
                Status::Passed => {}
                Status::Error(_) => code = 2,
                Status::Failed(index) => {
                    for outcome in self.results[file][*index].iter().flatten() {
                        match outcome.verdict {
                            Verdict::Violated | Verdict::Vacuous => return 1,
                            Verdict::Undetermined | Verdict::Possible if code == 0 => code = 3,
                            _ => {}
                        }
                    }
                }
            }
        }
        code
    }

    pub fn json(&self) -> Value {
        let mut tests = vec![];
        for (number, (item, file, test, status, executed)) in self.tests().enumerate() {
            let mut assertions = vec![];
            for &index in executed {
                for outcome in self.results[file][index].iter().flatten() {
                    let assertion = &item.assertions[index];
                    let outcome = json!({
                        "line": assertion.line,
                        "check": outcome.check,
                        "verdict": outcome.verdict,
                        "message": outcome.message,
                        "engine": outcome.engine,
                        "trace": outcome.trace,
                    });
                    assertions.push(json!(Classed { class: &assertion.class, outcome }));
                }
            }
            let mut entry = json!({
                "file": item.path.display().to_string(),
                "class": test.class,
                "method": test.method,
                "line": test.line,
                "passed": matches!(status, Status::Passed),
                "assertions": assertions,
            });
            match status {
                Status::Error(error) => entry["error"] = json!(error),
                Status::Failed(index) => entry["failure"] = json!(self.failure(item, file, *index, number).join("\n")),
                Status::Passed => {}
            }
            tests.push(entry);
        }
        let [passed, failed, errors] = self.count();
        json!({"tests": tests, "summary": {"tests": passed + failed + errors, "passed": passed, "failed": failed, "errors": errors, "seconds": self.seconds}})
    }

    pub fn text(&self) -> String {
        let mut lines = vec![];
        for (number, (item, file, test, status, _)) in self.tests().enumerate() {
            let name = format!("{}::{}", test.class, test.method);
            match status {
                Status::Passed => lines.push(escaped(&format!("ok      {name}"))),
                Status::Error(error) => {
                    lines.push(escaped(&format!("ERROR   {name}")));
                    lines.push(escaped(&format!("  {error}")));
                }
                Status::Failed(index) => {
                    lines.push(escaped(&format!("FAILED  {name}")));
                    lines.extend(self.failure(item, file, *index, number));
                }
            }
        }
        let [passed, failed, errors] = self.count();

        format!("{}\n\n{} tests: {passed} passed, {failed} failed, {errors} errors", lines.join("\n"), passed + failed + errors)
    }
}

pub(super) fn execute(ops: &[Op], results: &[std::result::Result<Vec<Outcome>, String>], executed: &mut Vec<usize>) -> Status {
    for op in ops {
        let Op::Assert(index) = op else { break };
        executed.push(*index);
        match &results[*index] {
            Err(error) => return Status::Error(error.clone()),
            Ok(outcomes) if outcomes.iter().any(|outcome| !outcome.passed) => return Status::Failed(*index),
            Ok(_) => {}
        }
    }

    Status::Passed
}
