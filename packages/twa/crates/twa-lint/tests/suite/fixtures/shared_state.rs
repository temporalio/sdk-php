use super::{findings, found, system_findings};

#[test]
fn shared_state() {
    let workflow = "SharedStateWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "static $calls", "shared state", [19, 16, 331, 337]),
            found(workflow, "global $config", "shared state", [20, 16, 358, 365]),
            found(workflow, "App\\Lint\\SharedStateWorkflow::$runs", "shared state", [21, 9, 375, 386]),
            found(workflow, "App\\Lint\\SharedStateWorkflow::$cache", "shared state", [22, 9, 398, 412]),
        ]
    );
    assert_eq!(
        system_findings("shared state"),
        vec![
            found("SystemWorkflow", "ini_set()", "shared state", [26, 9, 498, 505]),
            found("SystemWorkflow", "date_default_timezone_set()", "shared state", [27, 9, 534, 559]),
        ]
    );
}

#[test]
fn static_array_writes() {
    let workflow = "StaticWriteWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "App\\Lint\\StaticWriteWorkflow::$x", "shared state", [16, 10, 252, 260]),
            found(workflow, "App\\Lint\\StaticWriteWorkflow::$a", "shared state", [17, 15, 283, 291]),
            found(workflow, "App\\Lint\\StaticWriteWorkflow::$a", "shared state", [18, 21, 317, 325]),
        ]
    );
}

#[test]
fn static_reference() {
    let workflow = "StaticReference";
    assert_eq!(findings(workflow), vec![found(workflow, "App\\Lint\\StaticReference::$n", "shared state", [18, 19, 289, 297])]);
}

#[test]
fn static_array_changes() {
    let workflow = "StaticArrayChanges";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "App\\Lint\\StaticArrayChanges::$a", "shared state", [18, 20, 296, 304]),
            found(workflow, "App\\Lint\\StaticArrayChanges::$a", "shared state", [19, 23, 332, 340]),
            found(workflow, "App\\Lint\\StaticArrayChanges::$a", "shared state", [20, 14, 359, 367])
        ]
    );
}

#[test]
fn cycle_collection() {
    let workflow = "CycleCollection";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "gc_enable()", "shared state", [16, 9, 247, 256]),
            found(workflow, "gc_disable()", "shared state", [17, 9, 268, 278]),
            found(workflow, "gc_collect_cycles()", "shared state", [18, 16, 297, 314])
        ]
    );
}

#[test]
fn second_sorted_array_in_a_static_property() {
    let workflow = "SortedTogether";
    assert_eq!(findings(workflow), vec![found(workflow, "App\\Lint\\SortedTogether::$labels", "shared state", [19, 51, 354, 367])]);
}

#[test]
fn matches_in_a_static_property() {
    let workflow = "WrittenMatches";
    assert_eq!(findings(workflow), vec![found(workflow, "App\\Lint\\WrittenMatches::$matches", "shared state", [18, 39, 317, 331])]);
}
