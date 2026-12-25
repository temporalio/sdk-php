use super::{Place, findings, found, found_in};

#[test]
fn first_class_functions() {
    let workflow = "CallableWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "time()", "wall clock", [18, 9, 312, 363]), found(workflow, "getdate()", "wall clock", [18, 37, 340, 353]),]
    );
}

#[test]
fn stored_closure() {
    let workflow = "StoredClosure";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn stored_arrow() {
    let workflow = "StoredArrow";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn stored_callable() {
    let workflow = "StoredCallable";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn string_function() {
    let workflow = "StringFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 9, 267, 278])]);
}

#[test]
fn literal_function() {
    let workflow = "LiteralFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 17, 255, 261])]);
}

#[test]
fn user_function() {
    let workflow = "UserFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 31, 266, 272])]);
}

#[test]
fn user_array_function() {
    let workflow = "UserArrayFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 37, 277, 283])]);
}

#[test]
fn user_method() {
    let workflow = "UserMethod";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn user_array_method() {
    let workflow = "UserArrayMethod";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn invoke_function() {
    let workflow = "InvokeFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [18, 9, 302, 313])]);
}

#[test]
fn invoke_static() {
    let workflow = "InvokeStatic";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn invoke_method() {
    let workflow = "InvokeMethod";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 336, 340], &["App\\Lint\\InvokeMethod::clock"])]);
}

#[test]
fn constant_method() {
    let workflow = "ConstantMethod";
    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn indexed_callable() {
    let workflow = "IndexedCallable";
    assert_eq!(findings(workflow), vec![found(workflow, "mktime()", "wall clock", [18, 9, 321, 355])]);
}

#[test]
fn dynamic_method() {
    let workflow = "DynamicMethod";
    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "possible wall clock", [21, 16, 342, 346], &["App\\Lint\\DynamicMethod::first"]),
            found_in(workflow, "time()", "possible wall clock", [26, 16, 413, 417], &["App\\Lint\\DynamicMethod::second"])
        ]
    );
}

#[test]
fn dynamic_object() {
    let workflow = "DynamicObject";
    assert_eq!(
        findings(workflow),
        vec![
            Place {
                file: "workflows/Lint/CallClock.php".into(),
                ..found_in(workflow, "time()", "possible wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
            },
            Place {
                file: "workflows/Lint/CallClock.php".into(),
                ..found_in(workflow, "time()", "possible wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
            }
        ]
    );
}

#[test]
fn dynamic_array() {
    let workflow = "DynamicArray";
    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "possible wall clock", [21, 16, 343, 347], &["App\\Lint\\DynamicArray::first"]),
            found_in(workflow, "time()", "possible wall clock", [26, 16, 414, 418], &["App\\Lint\\DynamicArray::second"])
        ]
    );
}

#[test]
fn dynamic_static() {
    let workflow = "DynamicStatic";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "possible wall clock", [21, 16, 347, 351], &["App\\Lint\\DynamicStatic::read"])]);
}
