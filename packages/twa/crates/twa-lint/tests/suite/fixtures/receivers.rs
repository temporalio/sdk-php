use super::{Place, findings, found, found_in};

#[test]
fn method_dispatch() {
    let workflow = "DispatchWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "wall clock", [13, 45, 271, 275], &["App\\Lint\\DispatchBase::values", "App\\Lint\\DispatchBase::clock"]),
            found_in(workflow, "microtime()", "wall clock", [14, 38, 318, 327], &["App\\Lint\\DispatchBase::values", "App\\Lint\\DispatchBase::zone"]),
            found_in(workflow, "hrtime()", "wall clock", [15, 41, 373, 379], &["App\\Lint\\ReadsParent::fromParent", "App\\Lint\\DispatchBase::stamp"]),
            found(workflow, "uniqid()", "random value", [31, 47, 735, 741]),
        ]
    );
}

#[test]
fn typed_and_parenthesized_receivers() {
    let workflow = "ReceiverWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "wall clock", [12, 37, 190, 194], &["App\\Lint\\ReceiverWorkflow::read", "App\\Lint\\ClockSource::tick"]),
            found_in(workflow, "hrtime()", "wall clock", [13, 38, 237, 243], &["App\\Lint\\ClockSource::stamp"]),
        ]
    );
}

#[test]
fn local_receiver() {
    let workflow = "LocalReceiver";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn new_receiver() {
    let workflow = "NewReceiver";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn arrow_receiver() {
    let workflow = "ArrowReceiver";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn magic_invoke() {
    let workflow = "MagicInvoke";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 323, 327], &["App\\Lint\\MagicInvoke::__invoke"])]);
}

#[test]
fn magic_read() {
    let workflow = "MagicRead";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "possible wall clock", [21, 16, 337, 341], &["App\\Lint\\MagicRead::__get"])]);
}

#[test]
fn trait_alias() {
    let workflow = "TraitAlias";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/LiveClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 124, 128], &["App\\Lint\\LiveClock::now"])
        }]
    );
}

#[test]
fn trait_precedence() {
    let workflow = "TraitPrecedence";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/LiveClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 124, 128], &["App\\Lint\\LiveClock::now"])
        }]
    );
}

#[test]
fn enum_case() {
    let workflow = "EnumCase";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/ClockChoice.php".into(),
            ..found_in(workflow, "time()", "wall clock", [13, 16, 142, 146], &["App\\Lint\\ClockChoice::now"])
        }]
    );
}

#[test]
fn enum_static() {
    let workflow = "EnumStatic";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/ClockChoice.php".into(),
            ..found_in(workflow, "time()", "wall clock", [18, 16, 217, 221], &["App\\Lint\\ClockChoice::read"])
        }]
    );
}

#[test]
fn vendor_call() {
    assert_eq!(findings("VendorCallWorkflow"), vec![]);
}

#[test]
fn vendor_trait_method_of_a_project_class_in_a_closure() {
    let workflow = "CompensationLogger";

    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/Helper/Logger.php".into(),
            ..found_in(workflow, "file_put_contents()", "output", [16, 9, 269, 286], &["Psr\\Log\\LoggerTrait::debug", "App\\Lint\\Helper\\Logger::log"])
        }]
    );
}
