use super::kit::{BUDGET, LIMIT, model};
use crate::checker::CHECKER;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};
use twa_model::search::Budget;
use twa_model::verdict::{Outcome, Verdict, verdicts};

const BODY: &str = "yield Workflow::executeActivity('pay');";
const STUCK: &str = "#!/bin/sh\nexec sleep 60\n";

fn is_out_of_time(outcome: &Outcome) -> bool {
    outcome.verdict == Verdict::Undetermined && outcome.reasons == ["The class gets to its limit of time."]
}

#[test]
fn a_class_without_time_gives_the_reason_for_each_check() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verdict-limit-class");
    let model = model("limit-class", BODY);
    let outcomes = verdicts(Path::new(CHECKER), &folder, &model, BUDGET, Duration::ZERO).unwrap();

    assert_eq!(outcomes.len(), model.checks.len());
    assert!(outcomes.iter().all(is_out_of_time), "{outcomes:?}");
}

#[test]
fn a_class_ends_at_its_checks_times_the_seconds() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verdict-limit-budget");
    fs::create_dir_all(&folder).unwrap();
    let checker = folder.join("checker.sh");
    fs::write(&checker, STUCK).unwrap();
    fs::set_permissions(&checker, fs::Permissions::from_mode(0o755)).unwrap();
    let model = model("limit-budget", BODY);
    let started = Instant::now();
    let outcomes = verdicts(&checker, &folder, &model, BUDGET, Duration::from_secs(1)).unwrap();

    assert!(started.elapsed() < Duration::from_secs(model.checks.len() as u64 + 2), "{:?}", started.elapsed());
    assert!(outcomes.iter().all(is_out_of_time), "{outcomes:?}");
}

#[test]
fn a_search_ends_when_each_check_is_found() {
    let mut model = model("limit-found", "$paid = 0; while (true) { yield Workflow::executeActivity('pay'); $paid++; }");
    model.checks.retain(|check| check.name == "StandardStarts_pay");
    let started = Instant::now();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verdict-limit-found");
    let outcomes = verdicts(Path::new(CHECKER), &folder, &model, Budget { reduced_states: 100_000_000, ..BUDGET }, LIMIT).unwrap();

    assert_eq!(outcomes[0].verdict, Verdict::Holds);
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}
