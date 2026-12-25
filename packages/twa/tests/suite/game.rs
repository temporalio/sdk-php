use crate::engines::checked;
use crate::generated::Random;
use crate::support::{options, project};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use twa::{Cases, Outcome, Project, Verdict};

const PROGRAMS: u64 = 40;
const WORKERS: usize = 4;
const NO_ANSWER: &str = "The defect does not depend on the data that the model does not know.";
const CONDITIONS: [&str; 10] = [
    "$first > 0",
    "$first > 1",
    "$second > 0",
    "$second > 1",
    "$first > $second",
    "$first === 1",
    "!($first > 0)",
    "$count > 0",
    "$count === 1",
    "$first > 0 && $second > 1",
];

fn outcome(class: &str, settings: &Value) -> Outcome {
    checked(&format!("App\\Game\\{class}"), settings, "model").unwrap().remove(0)
}

fn never_drops() -> Value {
    json!({ "rules": { "Drops": { "never": { "started": "drop" } } } })
}

fn standard(check: &str, class: &str, settings: Value) -> Outcome {
    let mut settings = settings;
    settings["standard"] = json!(true);
    let outcomes = checked(&format!("App\\Game\\{class}"), &settings, "model").unwrap();

    outcomes.into_iter().find(|outcome| outcome.check == check).unwrap()
}

fn choices(outcome: &Outcome) -> usize {
    outcome.trace.iter().flat_map(|step| step.events.as_array().unwrap()).filter(|event| event["event"] == "choice").count()
}

fn check_with_results(class: &str, first: i64, second: i64, expected: Verdict) {
    let mut settings = never_drops();
    settings["results"] = json!({ "first": [first], "second": [second] });

    assert_eq!(checked(&format!("App\\Game\\{class}"), &settings, "run").unwrap()[0].verdict, expected);
}

#[test]
fn list_that_a_wait_does_not_read_is_a_defect_for_each_answer() {
    let found = standard("StandardNoOpenOperationAtTheEnd", "OtherListWorkflow", json!({}));

    assert_eq!(found.verdict, Verdict::Violated);
    assert_eq!(found.message, Some(format!("A run finishes with an open operation. {NO_ANSWER}")));
    assert_eq!(choices(&found), 1);
}

#[test]
fn real_worker_leaves_the_list_open_for_each_answer() {
    for first in [1, 2] {
        let settings = json!({ "results": { "first": [first] }, "standard": true });
        let outcomes = checked("App\\Game\\OtherListWorkflow", &settings, "run").unwrap();
        let found = outcomes.into_iter().find(|outcome| outcome.check == "StandardNoOpenOperationAtTheEnd").unwrap();

        assert_eq!(found.verdict, Verdict::Violated);
    }
}

#[test]
fn round_that_a_signal_stops_is_a_defect_for_each_answer() {
    let found = standard("StandardNoOpenOperationAtTheEnd", "UnfinishedRoundWorkflow", json!({ "signals": { "stop": [[]] }, "maxMessages": 1 }));

    assert_eq!(found.verdict, Verdict::Violated);
    assert_eq!(found.message, Some(format!("A run finishes with an open operation. {NO_ANSWER}")));
    assert_eq!(choices(&found), 1);
}

#[test]
fn state_that_each_answer_reaches_is_reachable() {
    let found = outcome("OtherListWorkflow", &json!({ "rules": { "Drops": { "reachable": { "started": "drop" } } } }));

    assert_eq!(found.verdict, Verdict::Holds);
    assert_eq!(found.message, None);
    assert_eq!(found.trace.len(), 0);
}

#[test]
fn equal_answers_do_not_prove_a_defect() {
    assert_eq!(outcome("CountedAnswersWorkflow", &never_drops()).verdict, Verdict::Possible);
}

#[test]
fn different_answers_can_avoid_the_defect() {
    check_with_results("CountedAnswersWorkflow", 2, 1, Verdict::Holds);
}

#[test]
fn other_branch_with_its_own_question_does_not_prove_a_defect() {
    assert_eq!(outcome("SecondAnswerWorkflow", &never_drops()).verdict, Verdict::Possible);
}

#[test]
fn both_questions_together_can_avoid_the_defect() {
    check_with_results("SecondAnswerWorkflow", 1, 1, Verdict::Holds);
}

#[test]
fn question_after_a_race_stays_possible() {
    assert_eq!(outcome("LateAnswerWorkflow", &never_drops()).verdict, Verdict::Possible);
}

#[test]
fn loop_with_an_unknown_number_of_rounds_stays_possible() {
    assert_eq!(outcome("OpenRoundsWorkflow", &never_drops()).verdict, Verdict::Possible);
}

#[test]
fn unknown_retry_limit_stays_possible() {
    let mut settings = never_drops();
    settings["failures"] = json!({ "count": [] });
    settings["lostAttempts"] = json!(2);

    assert_eq!(outcome("LostCountWorkflow", &settings).verdict, Verdict::Possible);
}

#[test]
fn search_that_stops_with_an_error_stays_possible() {
    let mut settings = never_drops();
    settings["arguments"] = json!([2_000_000_000]);

    assert_eq!(outcome("StoppedAnswerWorkflow", &settings).verdict, Verdict::Possible);
}

#[test]
fn search_without_an_error_is_certain() {
    let mut settings = never_drops();
    settings["arguments"] = json!([1]);

    assert_eq!(outcome("StoppedAnswerWorkflow", &settings).verdict, Verdict::Violated);
}

#[test]
fn wait_without_an_end_after_each_answer_never_finishes() {
    let found = standard("StandardFinishes", "StandingWorkflow", json!({}));

    assert_eq!(found.verdict, Verdict::Violated);
    assert_eq!(found.message, Some(format!("A run of the workflow does not finish when each signal and update of the world arrives. {NO_ANSWER}")));
}

#[test]
fn wait_without_an_end_after_one_answer_stays_possible() {
    assert_eq!(standard("StandardFinishes", "HalfStandingWorkflow", json!({})).verdict, Verdict::Possible);
}

fn block(random: &mut Random, depth: usize) -> String {
    let count = 1 + random.below(3);
    let statements: Vec<String> = (0..count).map(|_| statement(random, depth)).collect();

    statements.join("\n")
}

fn statement(random: &mut Random, depth: usize) -> String {
    match random.below(10) {
        0..=3 if depth > 0 => {
            let condition = CONDITIONS[random.below(CONDITIONS.len())];
            let (then, other) = (block(random, depth - 1), block(random, depth - 1));

            format!("if ({condition}) {{\n{then}\n}} else {{\n{other}\n}}")
        }
        0..=5 => "$count++;".into(),
        6 => "yield $stock->count($count);".into(),
        7 | 8 => "try {\nyield $stock->count($count);\n} catch (ActivityFailure) {\n$count++;\n}".into(),
        _ => "$stock->drop();".into(),
    }
}

fn program(seed: u64) -> String {
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let body = block(&mut random, 2);

    format!(
        "<?php\n\nnamespace Generated;\n\nuse App\\Game\\Stock;\nuse Temporal\\Exception\\Failure\\ActivityFailure;\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class Program\n{{\n#[WorkflowMethod]\npublic function run()\n{{\n$stock = Stock::activities();\n$first = yield $stock->first();\n$second = yield $stock->second();\n$count = 0;\n{body}\nif ($count === 1) {{\n$stock->drop();\n}}\n}}\n}}\n"
    )
}

fn verdicts(directory: &Path, results: &Value) -> [Verdict; 2] {
    let dropped = json!({ "started": "drop" });
    let settings = json!({
        "failures": { "first": [], "second": [] },
        "results": results,
        "rules": { "Drops": { "never": dropped }, "Reaches": { "reachable": dropped } }
    });
    let cases = Cases::convert(&Project::open(directory).unwrap(), "Generated\\Program", &options(settings)).unwrap();
    let outcomes = cases.check(&directory.join("model")).unwrap();

    [outcomes[0].verdict, outcomes[1].verdict]
}

fn wrong_worlds(seed: u64) -> (bool, Vec<String>) {
    let directory = twa::temp_directory("game").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    let game = project().join("workflows/Game");
    let autoload = json!({ "autoload": { "psr-4": { "Generated\\": "src", "App\\Game\\": game } } });
    std::fs::write(directory.join("composer.json"), autoload.to_string()).unwrap();
    std::fs::write(directory.join("src/Program.php"), program(seed)).unwrap();
    std::os::unix::fs::symlink(project().join("vendor"), directory.join("vendor")).unwrap();
    let is_certain = verdicts(&directory, &json!({})) == [Verdict::Violated, Verdict::Holds];
    let worlds = (0..9).filter(|_| is_certain).map(|world| (world / 3, world % 3));
    let wrong = worlds
        .filter(|(first, second)| verdicts(&directory, &json!({ "first": [first], "second": [second] })) != [Verdict::Violated, Verdict::Holds])
        .map(|(first, second)| format!("{seed}: first {first}, second {second}"))
        .collect();
    std::fs::remove_dir_all(&directory).unwrap();

    (is_certain, wrong)
}

#[test]
fn certain_defect_occurs_in_each_known_world() {
    let next = AtomicU64::new(0);
    let answers = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let seed @ 0..PROGRAMS = next.fetch_add(1, Ordering::Relaxed) {
                    let answer = wrong_worlds(seed);
                    answers.lock().unwrap().push(answer);
                }
            });
        }
    });
    let answers = answers.into_inner().unwrap();
    let wrong: Vec<&String> = answers.iter().flat_map(|(_, wrong)| wrong).collect();

    assert_eq!(wrong, Vec::<&String>::new());
    assert_eq!(answers.iter().filter(|(is_certain, _)| *is_certain).count(), 13);
}
