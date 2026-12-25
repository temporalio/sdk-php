use super::{findings, found};

#[test]
fn environment() {
    let workflow = "EnvironmentWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "getenv()", "environment", [17, 13, 278, 284]), found(workflow, "$_ENV", "environment", [17, 42, 307, 312])]
    );
}

#[test]
fn object_identity() {
    let workflow = "ObjectIdentityWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "spl_object_id()", "environment", [17, 13, 281, 294])]);
}

#[test]
fn environment_that_decides_no_command() {
    assert_eq!(findings("ProcessInformation"), vec![]);
}
