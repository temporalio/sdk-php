use crate::given::*;
use twa::model::tree::{Action, Block};

fn learn(line: usize, names: &[&str]) -> Block {
    let names = names.iter().map(|name| name.to_string());
    node(line, Action::Learn(names.collect()))
}

#[test]
fn a_new_value_makes_the_next_condition_certain() {
    let with_value = |value| {
        let body = block([
            write(2, &["size"]),
            value,
            when(3, "isBig", &["size"], start(3, 0)),
        ]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_value(vec![]), "possible");
    assert_eq!(with_value(learn(2, &["size"])), "certain");
    assert_eq!(with_value(learn(2, &["colour"])), "possible");
}

#[test]
fn a_time_limit_ends_a_wait_with_each_value() {
    let with_wait = |wait| {
        let body = block([wait, start(4, 0)]);
        colours(&workflow(&["print", "timer"], body))[0]
    };
    assert_eq!(with_wait(until(3, &["isReady"])), "possible");
    assert_eq!(with_wait(until_or_timer(3, &["isReady"], 1)), "certain");
}

#[test]
fn a_wait_ends_after_the_only_write_of_its_name() {
    let with_writes = |lines: &[usize]| {
        let writes = lines.iter().flat_map(|line| write(*line, &["isReady"]));
        let body = [writes.collect(), until(5, &["isReady"]), start(6, 0)].concat();
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_writes(&[]), "possible");
    assert_eq!(with_writes(&[2]), "certain");
    assert_eq!(with_writes(&[2, 3]), "possible");
}

#[test]
fn a_choice_without_a_step_is_not_a_guess() {
    let with_branches = |first, second| {
        let choice = choice(3, "isBig", &["size"], vec![first, second]);
        let body = block([write(2, &["size"]), choice, start(5, 0)]);
        colours(&workflow(&["print", "timer"], body))[0]
    };
    assert_eq!(with_branches(vec![], write(4, &["colour"])), "certain");
    assert_eq!(with_branches(vec![], call(4, 1)), "possible");
}

#[test]
fn a_loop_over_data_is_not_a_guess() {
    let with_body = |body| {
        let size = write(4, &["size"]);
        let is_big = when(5, "isBig", &["size"], node(5, Action::Break(1)));
        let body = block([
            write(2, &["pages"]),
            each(3, "pages", &["pages"], block([size, is_big, body])),
            start(6, 0),
        ]);
        colours(&workflow(&["print", "timer"], body))[0]
    };
    assert_eq!(with_body(write(5, &["colour"])), "certain");
    assert_eq!(with_body(call(5, 1)), "possible");
}
