use crate::checker::CHECKER;
use crate::reduction::kit;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use twa_model::search::{Answer, Budget, Reason, Search, Time};

const BUDGET: Budget = Budget { megabytes: 1000, reduced_states: 100 };
const LIMIT: Duration = Duration::from_secs(60);
const LARGE_FULL_GRAPH: &str = "full) echo '\"a large graph\"'; exec sleep 60;;";
const ABSENT: &str = r#"echo '{"status":"ok"}'"#;

fn answer(name: &str, checker: &Path, class: &str, check: &str, budget: Budget, limit: Duration) -> Answer {
    let model = kit::model(class);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("search-{name}"));
    let time = Time::of_a_class(limit);
    let search = Search::new(checker, &folder, &model, budget, &time).unwrap();

    search.answer(model.checks.iter().find(|own| own.name == check).unwrap()).unwrap()
}

fn script(name: &str, cases: &str) -> PathBuf {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("checker-{name}"));
    fs::write(&file, format!("#!/bin/sh\ncase \"${{PWD##*/}}\" in\n{cases}\nesac\n")).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();

    file
}

#[test]
fn a_small_graph_has_one_search() {
    let checker = script("small", &format!("full) {ABSENT};;\nreduced) touch started;;"));

    assert_eq!(answer("small", &checker, "Endless", "StandardFinishes", BUDGET, LIMIT), Answer::Absent);
    assert!(!Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-small/reduced/started").exists());
}

#[test]
fn all_checks_of_states_have_one_search() {
    let checker = script("together", &format!("full) echo >> runs; echo '\"found: StandardCanFinish\"'; {ABSENT};;"));
    let model = kit::model("Endless");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-together");
    let time = Time::of_a_class(LIMIT);
    let search = Search::new(&checker, &folder, &model, BUDGET, &time).unwrap();
    let check = |name: &str| model.checks.iter().find(|own| own.name == name).unwrap();
    _ = fs::remove_file(folder.join("full/runs"));

    assert!(search.finds(check("StandardCanFinish")).unwrap());
    assert!(!search.finds(check("StandardNoPhpError")).unwrap());
    assert_eq!(fs::read_to_string(folder.join("full/runs")).unwrap(), "\n");
}

#[test]
fn a_large_graph_starts_the_second_search() {
    let checker = script("large", &format!("{LARGE_FULL_GRAPH}\nreduced) {ABSENT};;"));

    assert_eq!(answer("large", &checker, "Endless", "StandardFinishes", BUDGET, LIMIT), Answer::Absent);
}

#[test]
fn the_checker_tells_that_a_graph_is_large() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-mark");
    Search::new(Path::new(CHECKER), &folder, &kit::model("Parallel8"), BUDGET, &Time::of_a_class(LIMIT)).unwrap();

    let output = Command::new(CHECKER)
        .args(["-json", "-deadlock", "-workers", "1", "-Xmx1g", "-config", "StandardNoPhpError.cfg", "Search.tla"])
        .current_dir(folder.join("full"))
        .output()
        .unwrap();
    assert!(String::from_utf8(output.stdout).unwrap().lines().any(|line| line == "\"a large graph\""));
}

#[test]
fn a_cut_is_not_a_decision() {
    assert!(matches!(answer("cut", Path::new(CHECKER), "Endless", "StandardFinishes", BUDGET, LIMIT), Answer::Found(_)));
}

#[test]
fn a_loop_that_does_not_close_gets_to_the_limit_of_states() {
    assert_eq!(answer("states", Path::new(CHECKER), "Counter", "StandardNoPhpError", BUDGET, LIMIT), Answer::Unknown(Reason::States));
}

#[test]
fn a_check_without_memory_has_no_answer() {
    let budget = Budget { megabytes: 6, ..BUDGET };

    assert_eq!(answer("memory", Path::new(CHECKER), "Endless", "StandardFinishes", budget, LIMIT), Answer::Unknown(Reason::Memory));
}

#[test]
fn a_check_without_time_has_no_answer() {
    let checker = script("time", r#"*) [ "$(ulimit -t)" = 1 ] && kill -s XCPU $$;;"#);

    assert_eq!(answer("time", &checker, "Endless", "StandardFinishes", BUDGET, Duration::from_secs(1)), Answer::Unknown(Reason::Seconds));
}
