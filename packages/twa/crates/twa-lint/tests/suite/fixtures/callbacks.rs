use super::{findings, found};

#[test]
fn map_callback() {
    let workflow = "MapCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 26, 260, 266])]);
}

#[test]
fn filter_callback() {
    let workflow = "FilterCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 34, 271, 277])]);
}

#[test]
fn sort_callback() {
    let workflow = "SortCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 31, 292, 298])]);
}

#[test]
fn walk_callback() {
    let workflow = "WalkCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 36, 297, 303])]);
}

#[test]
fn first_of_two_callbacks() {
    let workflow = "FirstOfTwoCallbacks";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 45, 287, 293])]);
}

#[test]
fn callback_of_a_pattern() {
    let workflow = "PatternCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 71, 309, 315])]);
}

#[test]
fn callback_that_runs_later() {
    let workflow = "LateCallback";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "register_shutdown_function()", "shared state", [16, 16, 251, 277]),
            found(workflow, "time()", "possible wall clock", [16, 43, 278, 284])
        ]
    );
}

#[test]
fn iterator_callback() {
    let workflow = "IteratorCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 56, 295, 301])]);
}
