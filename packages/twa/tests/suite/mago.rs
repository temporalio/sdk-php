use crate::support::project;
use mago_allocator::LocalArena;
use mago_database::GlobSettings;
use mago_database::file::{File, FileType};
use mago_extension::protocol::{FrameFlags, FrameKind};
use mago_extension::{Frame, WorkerCommand, WorkerPool, WorkerPoolOptions};
use mago_linter::Linter;
use mago_linter::external::ExternalLinter;
use mago_linter::settings::{RulesSettings, Settings};
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_reporting::Level;
use mago_syntax::parser::parse_file;
use serde_json::{Value, json};
use std::io::Write;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

const CHAIN: &str = "Call chain: App\\Lint\\WallClockWorkflow::run.";

type Shown = (String, Level, String, Vec<String>, Option<String>, String);

fn mago_lint(project: &Path, file: &str, codes: &[&str]) -> Vec<Shown> {
    mago_lint_with(project, file, codes, json!({}))
}

fn mago_lint_with(project: &Path, file: &str, codes: &[&str], rules: Value) -> Vec<Shown> {
    let command = WorkerCommand::new(env!("CARGO_BIN_EXE_twa")).with_argument("mago-worker").with_argument(project.as_os_str());
    let pool = Arc::new(WorkerPool::spawn(command, NonZeroUsize::MIN, WorkerPoolOptions::default()).unwrap());
    let mut external = ExternalLinter::initialize([pool], PHPVersion::PHP84).unwrap();
    external.configure(&serde_json::from_value::<RulesSettings>(rules).unwrap().extensions, GlobSettings::default()).unwrap();
    let source = File::read(project, &project.join(file), FileType::Host).unwrap();
    let arena = LocalArena::new();
    let program = parse_file(&arena, &source);
    let names = NameResolver::new(&arena).resolve(program);
    let codes: Vec<String> = codes.iter().map(|code| code.to_string()).collect();
    let linter = Linter::new(&arena, &Settings::default(), Some(&codes), false);
    let issues = linter.lint_with_external(&source, program, &names, &external).unwrap();

    issues
        .into_iter()
        .map(|issue| {
            let span = issue.annotations[0].span;
            let text = String::from_utf8_lossy(&source.contents[span.start.offset as usize..span.end.offset as usize]).into_owned();
            (issue.code.unwrap(), issue.level, issue.message.into(), issue.notes.into_iter().map(Into::into).collect(), issue.help.map(Into::into), text)
        })
        .collect()
}

fn wall_clock(construct: &str, text: &str) -> Shown {
    (
        "twa/determinism".into(),
        Level::Error,
        format!("Workflow code uses {construct}: wall clock."),
        vec![CHAIN.into()],
        Some("The time is different in a replay. Use Workflow::now().".into()),
        text.into(),
    )
}

fn with_syntax_error(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/mago").join(name);
    std::fs::create_dir_all(directory.join("src")).unwrap();
    let source = project().join("project-lint");
    for file in ["composer.json", "src/Clock.php", "src/FirstWorkflow.php"] {
        std::fs::copy(source.join(file), directory.join(file)).unwrap();
    }
    std::fs::write(
        directory.join("src/Unreadable.php"),
        "<?php\nnamespace Example;\nuse Temporal\\Workflow;\n#[Workflow\\WorkflowInterface]\nclass Unreadable {\n    #[Workflow\\WorkflowMethod]\n    public function run() { return ;;;; %; }\n}\n",
    )
    .unwrap();
    directory
}

#[test]
fn mago_shows_each_construct_of_a_line_at_its_own_place() {
    let shown = mago_lint(&project(), "workflows/Lint/WallClockWorkflow.php", &["twa/determinism", "twa/unreadable"]);

    assert_eq!(
        shown,
        vec![
            wall_clock("time()", "\\time"),
            wall_clock("mktime()", "mktime"),
            wall_clock("new DateTimeImmutable()", "new \\DateTimeImmutable()"),
            wall_clock("new DateTime()", "new \\DateTime('now')"),
            wall_clock("Carbon\\CarbonImmutable::now()", "CarbonImmutable::now()"),
        ]
    );
}

#[test]
fn mago_shows_an_unreadable_class_at_its_declaration() {
    let shown = mago_lint(&project().join("project-lint"), "src/EmptyWorkflow.php", &["twa/determinism", "twa/unreadable"]);

    assert_eq!(
        shown,
        vec![(
            "twa/unreadable".into(),
            Level::Warning,
            "The class Example\\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method.".into(),
            vec![],
            None,
            "final class EmptyWorkflow".into()
        )]
    );
}

#[test]
fn mago_shows_a_syntax_error_at_its_line() {
    let shown = mago_lint(&with_syntax_error("error-line"), "src/Unreadable.php", &["twa/determinism", "twa/unreadable"]);

    assert_eq!(
        shown,
        vec![(
            "twa/unreadable".into(),
            Level::Warning,
            "The class Example\\Unreadable is not checked: the parser does not accept the source: Unexpected token `Percent`.".into(),
            vec![],
            None,
            "public function run() { return ;;;; %; }".into()
        )]
    );
}

#[test]
fn mago_shows_the_findings_of_other_files_beside_a_syntax_error() {
    let shown = mago_lint(&with_syntax_error("other-files"), "src/FirstWorkflow.php", &["twa/determinism", "twa/unreadable"]);
    let random = |construct: &str, text: &str| -> Shown {
        (
            "twa/determinism".into(),
            Level::Error,
            format!("Workflow code uses {construct}: random value."),
            vec!["Call chain: Example\\FirstWorkflow::run.".into()],
            Some("The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().".into()),
            text.into(),
        )
    };

    assert_eq!(shown, vec![random("random_int()", "random_int"), random("rand()", "rand")]);
}

#[test]
fn mago_applies_the_rule_settings_to_our_rule_codes() {
    let rules = json!({
        "twa/determinism": {"level": "warning"},
        "twa/unreadable": {"exclude": ["src/EmptyWorkflow.php"]}
    });
    let codes = ["twa/determinism", "twa/unreadable"];
    let first = mago_lint_with(&project().join("project-lint"), "src/FirstWorkflow.php", &codes, rules.clone());
    let empty = mago_lint_with(&project().join("project-lint"), "src/EmptyWorkflow.php", &codes, rules);

    assert_eq!(
        first.iter().map(|(code, level, _, _, _, text)| (code.as_str(), *level, text.as_str())).collect::<Vec<_>>(),
        [("twa/determinism", Level::Warning, "random_int"), ("twa/determinism", Level::Warning, "rand"),]
    );
    assert_eq!(empty, vec![]);
}

#[test]
fn worker_reports_only_the_rules_that_mago_asks_for() {
    assert_eq!(mago_lint(&project(), "workflows/Lint/WallClockWorkflow.php", &["twa/unreadable"]), vec![]);
}

#[test]
fn worker_registers_no_analyzer_plugin_and_refuses_other_requests() {
    let mut worker = Command::new(env!("CARGO_BIN_EXE_twa")).arg("mago-worker").arg(project()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut input = worker.stdin.take().unwrap();
    let mut output = worker.stdout.take().unwrap();
    Frame::request(1, b"MANA\0\x02\0\x04\0\x01\0\0".to_vec()).write_to(&mut input, usize::MAX).unwrap();
    Frame::request(2, b"MANA\0\x02\0\x04\0\x0b\0\0".to_vec()).write_to(&mut input, usize::MAX).unwrap();
    Frame::shutdown().write_to(&mut input, usize::MAX).unwrap();
    input.flush().unwrap();

    let described = Frame::read_from(&mut output, usize::MAX).unwrap().unwrap();
    let refused = Frame::read_from(&mut output, usize::MAX).unwrap().unwrap();

    assert_eq!(
        (described.kind, described.id, described.payload),
        (FrameKind::Response, 1, b"MANA\0\x02\0\0\x80\x01\0\0\0\0\0\x01\0\0\0\x03twa\0\0\0\x03twa\0\0\0\x050.1.0\0\0\0\0\0".to_vec())
    );
    assert!(refused.flags.contains(FrameFlags::ERROR));
    assert_eq!((refused.id, refused.payload), (2, b"The twa worker answers only the lint requests of Mago.".to_vec()));
    assert!(worker.wait().unwrap().success());
}
