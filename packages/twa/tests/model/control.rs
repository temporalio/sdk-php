use crate::given::*;
use twa::model::Answer;
use twa::model::tree::{Action, Mode};

const GREEN: [&str; 3] = ["none", "none", "none"];

#[test]
fn a_jump_back_starts_the_activity_again() {
    let again = vec![catch(&[FAILURE], jump(5, 0))];
    let body = block([label(2, 0), guarded(3, call(4, 0), again, vec![])]);
    assert_eq!(colours(&workflow(&["print"], body)), GREEN);
}

#[test]
fn a_jump_over_the_wait_loses_the_activity() {
    let body = block([
        start(2, 0),
        when(3, "isFast", &["isFast"], jump(3, 0)),
        wait(4, Mode::All, &[0]),
        label(5, 0),
    ]);
    let expected = path(&[
        (2, "starts print"),
        (2, "the workflow completes"),
        (2, "nobody waits for print"),
    ]);
    let found = answers(&workflow(&["print"], body)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_jump_out_of_a_try_runs_its_finally() {
    let body = block([jump(3, 0), node(4, Action::Return)]);
    let body = block([
        guarded(2, body, vec![], start(5, 0)),
        node(6, Action::Return),
        label(7, 0),
        call(8, 1),
    ]);
    let expected = path(&[
        (5, "starts print"),
        (8, "starts bind"),
        (8, "bind completes"),
        (8, "the workflow completes"),
        (5, "nobody waits for print"),
    ]);
    let found = answers(&workflow(&["print", "bind"], body)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_jump_in_a_finally_stays_in_the_copy_of_the_finally() {
    let finally = block([jump(5, 0), call(6, 1), label(7, 0), start(8, 2)]);
    let body = guarded(2, call(3, 0), vec![], finally);
    let expected = path(&[
        (3, "starts print"),
        (3, "the workflow is cancelled"),
        (8, "cannot start pack: the scope is cancelled"),
    ]);
    let found = answers(&workflow(&["print", "bind", "pack"], body)).cancelled_cleanup;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_break_leaves_one_loop_or_two_loops() {
    let with_break = |loops| {
        let inner = endless(3, block([start(4, 0), node(5, Action::Break(loops))]));
        let outer = endless(2, block([inner, wait(6, Mode::All, &[0])]));
        colours(&workflow(&["print"], outer))
    };
    assert_eq!(with_break(1), GREEN);
    assert_eq!(with_break(2), ["certain", "none", "none"]);
}

#[test]
fn a_continue_repeats_the_inner_or_the_outer_loop() {
    let with_continue = |loops| {
        let end = when(3, "isLast", &["isLast"], node(3, Action::Return));
        let inner = endless(4, block([start(5, 0), node(6, Action::Continue(loops))]));
        colours(&workflow(&["print"], endless(2, block([end, inner]))))
    };
    assert_eq!(with_continue(1), GREEN);
    assert_eq!(with_continue(2), ["possible", "none", "none"]);
}

#[test]
fn a_return_runs_the_finally_first() {
    let body = block([call(3, 0), node(4, Action::Return)]);
    let body = block([guarded(2, body, vec![], start(5, 1)), call(6, 0)]);
    let expected = path(&[
        (3, "starts print"),
        (3, "print completes"),
        (5, "starts bind"),
        (5, "the workflow completes"),
        (5, "nobody waits for bind"),
    ]);
    let found = answers(&workflow(&["print", "bind"], body)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_return_in_a_finally_hides_the_failure() {
    let body = block([start(3, 0), call(4, 1)]);
    let body = guarded(2, body, vec![], node(5, Action::Return));
    let expected = path(&[
        (3, "starts print"),
        (4, "starts bind"),
        (4, "bind fails"),
        (5, "the workflow completes"),
        (3, "nobody waits for print"),
    ]);
    let throws = block([start(3, 0), node(4, THROW)]);
    let throws = guarded(2, throws, vec![], node(5, Action::Return));
    let after_a_throw = path(&[
        (3, "starts print"),
        (4, "the code throws an error"),
        (5, "the workflow completes"),
        (3, "nobody waits for print"),
    ]);
    let found = |body| answers(&workflow(&["print", "bind"], body)).lost_operation;
    assert_eq!(found(body), Answer::Certain(expected));
    assert_eq!(found(throws), Answer::Certain(after_a_throw));
}

#[test]
fn a_condition_that_the_path_asked_before_is_not_certain() {
    let with_last = |key: &str, names: &[&str]| {
        let body = block([
            when(2, "isBig", &["size"], start(2, 0)),
            when(3, key, names, wait(3, Mode::All, &[0])),
        ]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_last("isBig", &["size"]), "possible");
    assert_eq!(with_last("isSmall", &["size"]), "possible");
    assert_eq!(with_last("isRed", &["colour"]), "certain");
}

#[test]
fn a_write_makes_the_next_condition_not_certain() {
    let with_write = |names: &[&str]| {
        let body = block([write(2, names), when(3, "isBig", &["size"], start(3, 0))]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_write(&["size"]), "possible");
    assert_eq!(with_write(&["colour"]), "certain");
}
