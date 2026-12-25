use super::{findings, found, found_in};

#[test]
fn write_that_erases_the_data_of_a_message() {
    let workflow = "LostMessageWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "$this->orders before the wait", "lost message", [23, 13, 449, 462]),
            found_in(workflow, "$this->answer before the wait", "lost message", [54, 9, 1122, 1135], &["App\\Lint\\LostMessageWorkflow::ask"]),
        ]
    );
}

#[test]
fn write_that_erases_no_data_of_a_message() {
    assert_eq!(findings("KeptMessageWorkflow"), vec![]);
}

#[test]
fn handler_that_the_sdk_cannot_bind() {
    let given: Vec<_> = findings("UnboundHandlerWorkflow").into_iter().map(|finding| (finding.construct, finding.line, finding.reason)).collect();
    let expected = [
        ("App\\Lint\\Saga::onCancel()", 29),
        ("App\\Lint\\Saga::onCancel()", 59),
        ("App\\Lint\\Saga::onCancel()", 60),
        ("App\\Lint\\SagaWorkflow::onClose()", 61),
        ("App\\Lint\\Saga::check()", 62),
        ("App\\Lint\\Saga::status()", 63),
        ("App\\Lint\\Saga::__invoke()", 64),
    ];

    assert_eq!(given, expected.map(|(construct, line)| (construct.to_string(), line, "unbound handler".to_string())));
}

#[test]
fn exit_of_the_process() {
    let workflow = "ExitWorkflow";
    let given: Vec<_> = findings(workflow).into_iter().map(|finding| (finding.construct, finding.line, finding.reason)).collect();

    assert_eq!(given, [17, 20, 22].map(|line| ("exit".to_string(), line, "end of the process".to_string())));
}
