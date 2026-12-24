use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use twa::{Classed, LOCK, Model, ModelOptions, Project, Verdict, command_line_integer, hold, holds, lint, lint_project, read_file};

const USAGE: &str = "Usage: twa [check [--text]] <project> <workflow class> <output> [<options.json>]
       (check with no rule, no formula and no \"standard\" option runs the standard checks.)
       twa audit [--text] [--seconds <n>] [--memory <total MB>] <project> <output>
       twa snapshot <project> <workflow class> <file> [<options.json>]
       twa compatible --snapshot <file> <project> <class> <output>
       twa test [--text] [--run] [--seconds <n>] [--memory <total MB>] <project> <rule file or directory> <output>
       twa compatible <project> <old class> <new class> <output> [<options.json>]
       twa compatible --against <git ref> <project> <class> <output> [<options.json>]
       twa conform <project> <workflow class> <output> <options.json> <history.json>
       twa replay [--check <name>] <project> <workflow class> <outcome file> [<options.json>]
       twa mago-worker <project>
       twa lint <project> [<workflow class>]";
const OPTIONS: [(&str, &[&str]); 9] = [
    ("check", &["--text"]),
    ("test", &["--text", "--run", "--seconds", "--memory"]),
    ("audit", &["--text", "--seconds", "--memory"]),
    ("compatible", &["--snapshot", "--against"]),
    ("snapshot", &[]),
    ("conform", &[]),
    ("replay", &["--check"]),
    ("lint", &[]),
    ("mago-worker", &[]),
];
const WITHOUT_COMMAND: &str = "twa <project> <workflow class> <output>";
const AUDIT_SECONDS: u64 = 20;
const CHECK_SECONDS: u64 = 60;
const AUDIT_MEMORY: u32 = 1024;
const VENDOR: &str = "vendor";
const CLOSED_OUTPUT: i32 = 141;
const NOTHING_CHECKED: &str = "The audit checked no class, because the tool refused each workflow class. Read the error of each class in the report.";

fn main() -> ExitCode {
    twa::guard();
    let code = command();
    twa::shutdown();
    code
}

fn command() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let word = arguments.iter().find(|argument| !argument.starts_with("--"));
    let (command, options) = OPTIONS.iter().find(|(name, _)| word.is_some_and(|word| word == name)).copied().unwrap_or((WITHOUT_COMMAND, &[]));
    if let Some(option) = arguments.iter().find(|argument| argument.starts_with("--") && !options.contains(&argument.as_str())) {
        eprintln!("The command {command} has no option {option}. Remove {option}.");
        return ExitCode::from(2);
    }
    if arguments.first().is_some_and(|first| first == "audit") {
        let (paths, seconds, memory) = match limits(&arguments[1..]) {
            Ok(limits) => limits,
            Err(message) => {
                eprintln!("{message}");
                return ExitCode::from(2);
            }
        };
        let (flags, paths): (Vec<_>, Vec<_>) = paths.iter().partition(|argument| argument.starts_with("--"));
        let [project, output] = &paths[..] else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        let (seconds, memory) = (seconds.unwrap_or(AUDIT_SECONDS), memory.unwrap_or(AUDIT_MEMORY));
        return match owned(project, output, || Ok(twa::audit(Path::new(project), Path::new(output), seconds, memory)?)) {
            Ok((report, text)) => {
                if flags.iter().any(|flag| *flag == "--text") {
                    print(format_args!("{text}"));
                } else {
                    print(format_args!("{report}"));
                }
                let summary = &report["summary"];
                let verdicts = || {
                    report["classes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|class| class["outcomes"].as_array().into_iter().flatten())
                        .map(|outcome| &outcome["verdict"])
                };
                if summary["violated"] != 0 || summary["findings"] != 0 {
                    ExitCode::FAILURE
                } else if summary["checked"] == 0 {
                    eprintln!("{NOTHING_CHECKED}");
                    ExitCode::from(2)
                } else if verdicts().any(|verdict| verdict == "error") {
                    ExitCode::from(2)
                } else if verdicts().any(|verdict| verdict == "undetermined" || verdict == "possible") {
                    ExitCode::from(3)
                } else {
                    ExitCode::SUCCESS
                }
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "snapshot") {
        let [_, project, class, file, options @ ..] = &arguments[..] else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        if options.len() > 1 {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        let written = Project::open(Path::new(project)).and_then(|project| {
            let class = project.resolve(class)?;
            Ok((project.snapshot(&class, Path::new(file), options.first().map(Path::new))?, class))
        });
        return match written {
            Ok((commands, class)) => {
                print(format_args!("The tool wrote the snapshot of {class} with {commands} commands to {file}."));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "compatible") {
        let result = match &arguments[1..] {
            [flag, file, project, class, output] if flag == "--snapshot" => {
                owned(project, output, || Ok(Project::compatible_snapshot(Path::new(file), Path::new(project), class, Path::new(output), CHECK_SECONDS)?))
            }
            [flag, reference, project, class, output, options @ ..] if flag == "--against" && options.len() <= 1 => read(options.first()).and_then(|world| {
                owned(project, output, || Ok(Project::compatible_against(Path::new(project), reference, class, limited(world), Path::new(output))?))
            }),
            [project, old, new, output, options @ ..] if project != "--against" && project != "--snapshot" && options.len() <= 1 => read(options.first())
                .and_then(|world| {
                    owned(project, output, || {
                        let project = Project::open(Path::new(project))?;
                        Ok(twa::compatible(&project, &project.resolve(old)?, &project.resolve(new)?, limited(world), Path::new(output))?)
                    })
                }),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        };
        return match result {
            Ok(report) => {
                print(format_args!("{report}"));
                answered(&report["compatible"])
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "test") {
        let (rest, seconds, memory) = match limits(&arguments[1..]) {
            Ok(limits) => limits,
            Err(message) => {
                eprintln!("{message}");
                return ExitCode::from(2);
            }
        };
        let (flags, paths): (Vec<_>, Vec<_>) = rest.iter().partition(|argument| argument.starts_with("--"));
        let [project, rules, output] = &paths[..] else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        return match owned(project, output, || {
            Ok(twa::test(
                Path::new(project),
                Path::new(rules),
                Path::new(output),
                flags.iter().any(|flag| *flag == "--run"),
                Some(seconds.unwrap_or(CHECK_SECONDS)),
                memory,
            )?)
        }) {
            Ok(report) => {
                if flags.iter().any(|flag| *flag == "--text") {
                    print(format_args!("{}", report.text()));
                } else {
                    print(format_args!("{}", report.json()));
                }
                ExitCode::from(report.exit_code())
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "replay") {
        let mut rest = arguments[1..].to_vec();
        let check = match rest.iter().position(|argument| argument == "--check") {
            Some(index) if index + 1 < rest.len() => rest.drain(index..=index + 1).nth(1),
            Some(_) => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            None => None,
        };
        let (project, workflow, trace, options) = match &rest[..] {
            [project, workflow, trace] => (project, workflow, trace, None),
            [project, workflow, trace, options] => (project, workflow, trace, Some(options)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        };
        return match replay(project, workflow, trace, options, check.as_deref()) {
            Ok((text, equal)) => {
                print(format_args!("{text}"));
                if equal { ExitCode::SUCCESS } else { ExitCode::FAILURE }
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "lint") {
        return check_determinism(&arguments[1..]);
    }
    if arguments.first().is_some_and(|first| first == "mago-worker") {
        let [_, project] = &arguments[..] else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        return match twa::serve_mago(Path::new(project)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if arguments.first().is_some_and(|first| first == "conform") {
        let [_, project, workflow, output, options, history] = &arguments[..] else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        return match owned(project, output, || conform(project, workflow, output, options, history)) {
            Ok(report) => {
                print(format_args!("{report}"));
                answered(&report["conforms"])
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    let (check, text, rest) = match &arguments[..] {
        [command, flag, rest @ ..] if command == "check" && flag == "--text" => (true, true, rest),
        [command, rest @ ..] if command == "check" => (true, false, rest),
        rest => (false, false, rest),
    };
    let (project, workflow, output, options) = match rest {
        [project, workflow, output] => (project, workflow, output, None),
        [project, workflow, output, options] => (project, workflow, output, Some(options)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = read(options).and_then(|options| {
        owned(project, output, || match check {
            true => run(project, workflow, limited(options), output, text),
            false => convert(project, workflow, &options, output),
        })
    });
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn answered(answer: &serde_json::Value) -> ExitCode {
    match answer.as_bool() {
        Some(true) => ExitCode::SUCCESS,
        Some(false) => ExitCode::FAILURE,
        None => ExitCode::from(3),
    }
}

type Limits = (Vec<String>, Option<u64>, Option<u32>);

fn limits(arguments: &[String]) -> Result<Limits, String> {
    let (mut seconds, mut memory) = (None, None);
    let mut rest = vec![];
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--seconds" => seconds = Some(command_line_integer("seconds", arguments.next().ok_or(USAGE)?)?),
            "--memory" => memory = Some(command_line_integer("memory", arguments.next().ok_or(USAGE)?)?),
            _ => rest.push(argument.clone()),
        }
    }

    Ok((rest, seconds, memory))
}

fn owned<T>(project: &str, output: &str, job: impl FnOnce() -> Result<T, Box<dyn std::error::Error>>) -> Result<T, Box<dyn std::error::Error>> {
    let lock_path = Path::new(output).join(LOCK);
    let unwritable = |error: std::io::Error| {
        let reason = match error.kind() {
            ErrorKind::AlreadyExists => "the path is a file".to_string(),
            ErrorKind::NotADirectory => "a part of the path is a file".to_string(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "the tool has no permission to write there".to_string(),
            _ => error.to_string(),
        };
        format!("The tool cannot write into the output directory {output}, because {reason}. Give an output directory that the tool can write.")
    };
    let project_directory = Path::new(project).canonicalize().ok();
    let output_directory = canonical(Path::new(output));
    let place = if project_directory.is_some() && output_directory == project_directory {
        Some("is the project directory")
    } else if let (Some(output), Some(project)) = (&output_directory, &project_directory)
        && (output.starts_with(project.join(VENDOR)) || project.join(VENDOR).canonicalize().is_ok_and(|vendor| output.starts_with(vendor)))
    {
        Some("is inside the vendor directory of the project")
    } else {
        None
    };
    if let Some(place) = place {
        return Err(format!(
            "The output directory {output} {place}. Give a separate output directory, because the tool overwrites the files there that have the names of its model files."
        )
        .into());
    }
    std::fs::create_dir_all(output).map_err(unwritable)?;
    let lock = File::create(&lock_path).map_err(unwritable)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(format!(
                "Another twa command uses the output directory {output}. Give each command its own output directory, or wait until that command ends."
            )
            .into());
        }
        Err(TryLockError::Error(error)) => return Err(error.into()),
    }
    hold(lock);
    let result = job();
    if holds(&lock_path) {
        return result;
    }
    Err(format!("The output directory {output} went away while the command ran. Keep the output directory until the command ends.").into())
}

fn canonical(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let (existing, mut result) = path.ancestors().find_map(|ancestor| Some((ancestor, ancestor.canonicalize().ok()?)))?;
    for component in path.strip_prefix(existing).ok()?.components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::Normal(name) => result.push(name),
            _ => {}
        }
    }

    Some(result)
}

fn print(text: std::fmt::Arguments) {
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        twa::shutdown();
        if error.kind() != ErrorKind::BrokenPipe {
            eprintln!("The tool cannot write its report to the standard output: {error}. Give a standard output that accepts the report.");
            std::process::exit(2);
        }
        std::process::exit(CLOSED_OUTPUT);
    }
}

fn read(options: Option<&String>) -> Result<ModelOptions, Box<dyn std::error::Error>> {
    Ok(match options {
        Some(path) => ModelOptions::from_json(&read_file(Path::new(path))?)?,
        None => ModelOptions::default(),
    })
}

fn convert(project: &str, workflow: &str, options: &ModelOptions, output: &str) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let project = Project::open(Path::new(project))?;
    let model = Model::convert(&project, &project.resolve(workflow)?, options)?;

    print(format_args!("{}", model.save(Path::new(output))?.display()));
    Ok(ExitCode::SUCCESS)
}

fn limited(mut options: ModelOptions) -> ModelOptions {
    options.seconds.get_or_insert(CHECK_SECONDS);
    options
}

fn run(project: &str, workflow: &str, mut options: ModelOptions, output: &str, text: bool) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let project = Project::open(Path::new(project))?;
    let workflow = &project.resolve(workflow)?;
    let outcomes = twa::check(&project, workflow, &options, Path::new(output))?;
    if text {
        if let Some(outcome) = outcomes.iter().find(|outcome| !outcome.trace.is_empty()) {
            options.arguments = outcome.start_arguments(&project, workflow, &options)?;
        }
        print(format_args!("{}", twa::report(workflow, &options, &outcomes)));
    } else {
        let classed: Vec<_> = outcomes.iter().map(|outcome| Classed { class: workflow, outcome }).collect();
        print(format_args!("{}", serde_json::to_string_pretty(&classed)?));
    }
    Ok(if outcomes.iter().any(|outcome| matches!(outcome.verdict, Verdict::Violated | Verdict::Vacuous)) {
        ExitCode::FAILURE
    } else if outcomes.iter().any(|outcome| outcome.verdict == Verdict::Error) {
        ExitCode::from(2)
    } else if outcomes.iter().any(|outcome| matches!(outcome.verdict, Verdict::Undetermined | Verdict::Possible)) {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    })
}

fn replay(project: &str, workflow: &str, trace: &str, options: Option<&String>, check: Option<&str>) -> Result<(String, bool), Box<dyn std::error::Error>> {
    let options = read(options)?;
    let file = serde_json::from_slice(&read_file(Path::new(trace))?)?;

    let project = Project::open(Path::new(project))?;
    Ok(twa::replay(&project, &project.resolve(workflow)?, &options, &file, check)?)
}

fn check_determinism(arguments: &[String]) -> ExitCode {
    let (project, workflow) = match arguments {
        [project] => return check_project_determinism(project),
        [project, workflow] => (project, workflow),
        _ => {
            eprintln!("Usage: {}", USAGE.lines().next_back().unwrap().trim_start());
            return ExitCode::from(2);
        }
    };
    match Project::open(Path::new(project)).and_then(|opened| opened.resolve(workflow)).and_then(|workflow| lint(Path::new(project), &workflow)) {
        Ok(findings) => {
            print(format_args!("{}", serde_json::to_string_pretty(&findings).unwrap_or_default()));
            if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn check_project_determinism(project: &str) -> ExitCode {
    match lint_project(Path::new(project)) {
        Ok((findings, unreadable)) => {
            print(format_args!("{}", serde_json::to_string_pretty(&findings).unwrap_or_default()));
            for class in &unreadable {
                eprintln!("{}", class.message);
            }
            if !unreadable.is_empty() {
                ExitCode::from(2)
            } else if findings.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn conform(project: &str, workflow: &str, output: &str, options: &String, history: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let options = limited(read(Some(options))?);
    let history = serde_json::from_slice(&read_file(Path::new(history))?)?;

    let project = Project::open(Path::new(project))?;
    Ok(twa::conform(&project, &project.resolve(workflow)?, &options, Path::new(output), &history)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_without_seconds_stops_after_sixty_seconds() {
        assert_eq!(limited(ModelOptions::default()).seconds, Some(60));
    }

    #[test]
    fn check_keeps_the_given_seconds() {
        let mut options = ModelOptions::default();
        options.seconds = Some(0);

        assert_eq!(limited(options).seconds, Some(0));
    }
}
