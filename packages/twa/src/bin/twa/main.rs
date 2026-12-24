mod audit;
mod check;
mod compatible;
mod conform;
mod convert;
mod limits;
mod lint;
mod mago_worker;
mod options;
mod output;
mod print;
mod replay;
mod snapshot;
mod test;
#[cfg(test)]
mod tests;

use audit::audit_command;
use check::check_command;
use compatible::compatible_command;
use conform::conform_command;
use lint::check_determinism;
use mago_worker::mago_worker_command;
use replay::replay_command;
use snapshot::snapshot_command;
use std::process::ExitCode;
use test::test_command;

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
const CHECK_SECONDS: u64 = 60;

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
        return audit_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "snapshot") {
        return snapshot_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "compatible") {
        return compatible_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "test") {
        return test_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "replay") {
        return replay_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "lint") {
        return check_determinism(&arguments[1..]);
    }
    if arguments.first().is_some_and(|first| first == "mago-worker") {
        return mago_worker_command(&arguments);
    }
    if arguments.first().is_some_and(|first| first == "conform") {
        return conform_command(&arguments);
    }
    check_command(&arguments)
}
