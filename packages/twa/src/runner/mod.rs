mod calls;
mod expression;
mod groups;
mod json;
mod method;
mod reader;
mod report;
mod world;

use crate::ast::ClassKind;
use crate::error::{Error, Result};
use crate::model::Outcome;
use crate::options::{Engine, ModelOptions};
use crate::project::Project;
use groups::{evaluate, grouped};
use reader::{Op, Reader, Unread};
use report::{Status, execute};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub use report::Report;

type Read<T> = std::result::Result<T, Unread>;
type Results = Vec<Vec<std::result::Result<Vec<Outcome>, String>>>;

pub struct RuleFile {
    pub path: PathBuf,
    pub tests: Vec<Test>,
    pub assertions: Vec<Assertion>,
}

pub struct Test {
    pub class: String,
    pub method: String,
    pub line: u32,
    program: std::result::Result<Vec<Op>, String>,
}

pub struct Assertion {
    pub class: String,
    pub options: Value,
    pub line: u32,
    checks: &'static str,
}

pub fn read(project: &Project, path: &Path) -> Result<RuleFile> {
    let (classes, _) = crate::parser::parse(path, &project.directory)?;
    let mut file = RuleFile { path: path.to_path_buf(), tests: vec![], assertions: vec![] };
    for class in classes.iter().filter(|class| class.kind == ClassKind::Class) {
        let mut reader = Reader { project, class, assertions: std::mem::take(&mut file.assertions), properties: HashMap::new(), calls: vec![] };
        for method in class.methods.iter().filter(|method| method.is_public && method.name.starts_with("test")) {
            let first = reader.assertions.len();
            let program = reader.test(method).map_err(|unread| {
                reader.assertions.truncate(first);
                format!("The rule file {}:{} {}", path.display(), unread.line, unread.message)
            });
            file.tests.push(Test { class: class.name.clone(), method: method.name.clone(), line: method.at.line, program });
        }
        file.assertions = reader.assertions;
    }

    Ok(file)
}

pub fn test(directory: &Path, rules: &Path, output: &Path, engine: bool, seconds: Option<u64>, memory: Option<u32>) -> Result<Report> {
    let start = Instant::now();
    let paths = match rules.is_dir() {
        true => crate::project::walk(rules)?.into_iter().filter(|path| path.to_string_lossy().ends_with("Test.php")).collect(),
        false => vec![rules.to_path_buf()],
    };
    let project = Project::open(directory)?;
    let files = paths.iter().map(|path| read(&project, path)).collect::<Result<Vec<_>>>()?;
    let mut results: Results = files.iter().map(|file| file.assertions.iter().map(|_| Err(String::new())).collect()).collect();
    let members = files.iter().enumerate().flat_map(|(file, item)| (0..item.assertions.len()).map(move |index| (file, index)));
    let groups = grouped(&files, members, false);
    let mut retry = vec![];
    for (group, result) in groups.iter().zip(evaluate(&project, &groups, output, 0, engine, seconds, memory)) {
        match result {
            Ok(outcomes) => {
                for &(file, index) in &group.members {
                    results[file][index] = group.outcomes(&outcomes, &files[file].assertions[index]);
                }
            }
            Err(error) if group.members.len() > 1 && !matches!(error, Error::Unsupported { .. }) => retry.extend(group.members.iter().copied()),
            Err(error) => {
                for &(file, index) in &group.members {
                    results[file][index] = Err(error.to_string());
                }
            }
        }
    }
    let singles = grouped(&files, retry, true);
    for (group, result) in singles.iter().zip(evaluate(&project, &singles, output, groups.len(), engine, seconds, memory)) {
        let (file, index) = group.members[0];
        results[file][index] = result.map_err(|error| error.to_string()).and_then(|outcomes| group.outcomes(&outcomes, &files[file].assertions[index]));
    }
    let mut shown = vec![];
    for (file, item) in files.iter().enumerate() {
        let mut items = vec![];
        for (index, assertion) in item.assertions.iter().enumerate() {
            let mut options: ModelOptions = serde_json::from_value(assertion.options.clone()).unwrap_or_default();
            let traced = results[file][index].iter().flatten().find(|outcome| !outcome.trace.is_empty());
            if let Some(arguments) = traced.and_then(|outcome| outcome.start_arguments(&project, &assertion.class, &options).ok()) {
                options.arguments = arguments;
            }
            items.push(options);
        }
        shown.push(items);
    }
    let mut statuses = vec![];
    for (file, item) in files.iter().enumerate() {
        let mut items = vec![];
        for test in &item.tests {
            let mut executed = vec![];
            let status = match &test.program {
                Err(error) => Status::Error(error.clone()),
                Ok(ops) => execute(ops, &results[file], &mut executed),
            };
            items.push((status, executed));
        }
        statuses.push(items);
    }

    let report =
        Report { project: directory.to_path_buf(), output: output.to_path_buf(), files, results, statuses, shown, seconds: start.elapsed().as_secs_f64() };
    std::fs::create_dir_all(output)?;
    for (number, (item, file, _, status, _)) in report.tests().enumerate() {
        if let Status::Failed(index) = status {
            let mut options = item.assertions[*index].options.clone();
            if report.results[file][*index].iter().flatten().any(|outcome| outcome.engine == Engine::Run) {
                options["engine"] = json!("run");
            }
            if let Some(seconds) = seconds {
                options["seconds"] = json!(seconds);
            }
            if let Some(memory) = memory {
                options["memory"] = json!(memory);
            }
            std::fs::write(report.repeat_path(number).with_extension("json"), options.to_string())?;
        }
    }

    Ok(report)
}
