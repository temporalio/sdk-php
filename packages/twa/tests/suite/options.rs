use crate::support::project;
use std::process::Command;

fn refused(input: &str, message: &str) {
    refused_for("App\\SignalWorkflow", input, message);
}

fn refused_for(class: &str, input: &str, message: &str) {
    let directory = project().join("../../target").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("options.json");
    std::fs::write(&file, input).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("check").arg(project()).arg(class).arg(directory).arg(file).output().unwrap();
    assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), format!("{message}\n")));
}

#[test]
fn signal_delivery_needs_a_list() {
    refused(
        r#"{"maxMessages":2,"signals":{"addName":["Anna"]}}"#,
        r#"The option "signals" must map each signal name to a list of deliveries. Each delivery is a list of arguments. Example: {"signals": {"addName": [["Anna"]]}}."#,
    );
}

#[test]
fn result_needs_a_list() {
    refused(
        r#"{"results":{"pay":true}}"#,
        r#"The option "results" must map each operation name to a list of results. Example: {"results": {"pay": [true, false]}}."#,
    );
}

#[test]
fn named_arguments_need_lists() {
    refused(
        r#"{"arguments":{"small":1}}"#,
        r#"The option "arguments" must be a list of arguments or an object with at least one named list. Example: {"arguments": {"small": [1]}}."#,
    );
}

#[test]
fn empty_named_arguments() {
    refused(
        r#"{"arguments":{}}"#,
        r#"The option "arguments" must be a list of arguments or an object with at least one named list. Example: {"arguments": {"small": [1]}}."#,
    );
}

#[test]
fn invalid_rule_expression() {
    refused(
        r#"{"rules":{"test":{"always":{"completed":3}}}}"#,
        r#"The option "rules" must map each rule name to a rule with one check and an optional given case. Example: {"rules": {"Ends": {"eventually": "finished"}}}."#,
    );
}

#[test]
fn unknown_option() {
    refused(r#"{"unknown":1}"#, r#"The option "unknown" is not known. Remove it or use an option from docs/usage.md."#);
}

#[test]
fn misspelled_option() {
    refused(r#"{"maxMesages":1}"#, r#"The option "maxMesages" is not known. Use "maxMessages". Example: {"maxMessages": 2}."#);
}

#[test]
fn null_switch() {
    refused(r#"{"cancellable":null}"#, r#"The option "cancellable" must be true or false. Example: {"cancellable": true}."#);
}

#[test]
fn invalid_engine() {
    refused(r#"{"engine":"fast"}"#, r#"The option "engine" must be "model" or "run". Example: {"engine": "model"}."#);
}

#[test]
fn negative_count() {
    refused(r#"{"maxOperations":-1}"#, r#"The option "maxOperations" must be an integer from 0 to 2147483647. Example: {"maxOperations": 8}."#);
}

#[test]
fn zero_batch_size() {
    refused(r#"{"batchSize":0}"#, r#"The option "batchSize" must be an integer from 1 to 2147483647. Example: {"batchSize": 1}."#);
}

#[test]
fn memory_overflow() {
    refused(r#"{"memory":4294967296}"#, r#"The option "memory" must be an integer from 2 to 1048576 MB. Example: {"memory": 1024}."#);
}

#[test]
fn memory_above_the_largest_value() {
    refused(r#"{"memory":1048577}"#, r#"The option "memory" must be an integer from 2 to 1048576 MB. Example: {"memory": 1024}."#);
}

#[test]
fn seconds_above_the_largest_value() {
    refused(r#"{"seconds":86401}"#, r#"The option "seconds" must be an integer from 0 to 86400. Example: {"seconds": 30}."#);
}

#[test]
fn audit_memory_above_the_largest_value() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--memory", "1048577"])
        .arg(project().join("audit"))
        .arg(project().join("../../target/audit_memory_above_the_largest_value"))
        .output()
        .unwrap();
    let message = "The option --memory must be an integer from 2 to 1048576 MB. Example: --memory 1024.\n";
    assert_eq!((output.status.code(), output.stdout, String::from_utf8(output.stderr).unwrap()), (Some(2), Vec::new(), message.to_string()));
}

#[test]
fn argument_list_longer_than_the_parameters_is_refused() {
    refused_for(
        "App\\LoggerWorkflow",
        r#"{"arguments": ["Anna", "Boris", 3]}"#,
        r#"The option "arguments" has 3 values, but the workflow method App\LoggerWorkflow::run() has 1 parameter. Remove the extra values. The first extra value is "Boris" at position 2."#,
    );
}

#[test]
fn argument_tuple_longer_than_the_parameters_is_refused() {
    refused_for(
        "App\\ContinueAsNewWorkflow",
        r#"{"arguments": {"short": [1, 2], "long": [1, 2, 3]}}"#,
        r#"The tuple long of the option "arguments" has 3 values, but the workflow method App\ContinueAsNewWorkflow::run() has 2 parameters. Remove the extra values. The first extra value is 3 at position 3."#,
    );
}

#[test]
fn missing_json_value() {
    refused(r#"{"signals": }"#, r#"Check the JSON at line 1, column 13. The options file must contain one JSON object. Example: {"engine": "model"}."#);
}

#[test]
fn options_nested_deeper_than_the_json_limit() {
    refused(
        &format!(r#"{{"rules": {}{}}}"#, "[".repeat(127), "]".repeat(127)),
        "The options file nests JSON values deeper than 127 levels at line 1, column 137. Use at most 127 levels.",
    );
}

#[test]
fn root_list() {
    refused("[]", r#"The options file must contain one JSON object. Example: {"engine": "model"}."#);
}

#[test]
fn seconds_overflow() {
    refused(r#"{"seconds":18446744073709551615,"standard":true}"#, r#"The option "seconds" must be an integer from 0 to 86400. Example: {"seconds": 30}."#);
}

#[test]
fn audit_seconds_overflow() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["audit", "--seconds", "18446744073709551615"])
        .arg(project().join("audit"))
        .arg(project().join("../../target/audit_seconds_overflow"))
        .output()
        .unwrap();
    let message = "The option --seconds must be an integer from 0 to 86400. Example: --seconds 30.\n";
    assert_eq!((output.status.code(), output.stdout, String::from_utf8(output.stderr).unwrap()), (Some(2), Vec::new(), message.to_string()));
}

#[test]
fn count_larger_than_the_checker_integer() {
    refused(
        r#"{"maxMessages":2147483648,"standard":true}"#,
        r#"The option "maxMessages" must be an integer from 0 to 2147483647. Example: {"maxMessages": 2}."#,
    );
}

#[test]
fn rule_name_of_the_workflow_class() {
    refused(
        r#"{"rules":{"SignalWorkflow":{"eventually":"finished"}}}"#,
        "The rule name SignalWorkflow is already in use, because the model defines it. Give the rule another name.",
    );
}

#[test]
fn rule_name_that_is_a_keyword() {
    refused(
        r#"{"rules":{"LET":{"eventually":"finished"}}}"#,
        "The rule name LET is already in use, because it is a keyword of TLA+. Give the rule another name.",
    );
}

#[test]
fn rule_name_with_a_fairness_prefix() {
    refused(r#"{"rules":{"WF_finish":{"eventually":"finished"}}}"#, "The rule name WF_finish is not an identifier.");
}

#[test]
fn float_result() {
    refused(
        r#"{"results":{"a":[1e100]},"standard":true}"#,
        r#"The option "results" contains the number 1e+100. The model has only integers from -2147483647 to 2147483647. Give the option "engine": "run"."#,
    );
}

#[test]
fn rule_value_larger_than_the_checker_integer() {
    refused(
        r#"{"rules":{"Large":{"never":{"equals":[{"property":["input"]},{"value":2147483648}]}}}}"#,
        r#"The option "rules" contains the number 2147483648. The model has only integers from -2147483647 to 2147483647. Give the option "engine": "run"."#,
    );
}

#[test]
fn key_twice_at_the_top_is_refused() {
    refused(r#"{"engine":"run","engine":"model"}"#, "The options have the key engine twice at line 1. Give each key once.");
}

#[test]
fn rule_name_twice_is_refused() {
    refused(
        "{\n  \"rules\": {\n    \"Goal\": {\"never\": \"finished\"},\n    \"Goal\": {}\n  }\n}\n",
        "The options have the key Goal twice at line 4. Give each key once.",
    );
}

#[test]
fn missing_options_file_names_the_directory_of_a_relative_path() {
    let directory = project().join("../../target").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let directory = directory.canonicalize().unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .current_dir(&directory)
        .arg("check")
        .arg(project())
        .arg("App\\SignalWorkflow")
        .arg(directory.join("output"))
        .arg("absent.json")
        .output()
        .unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stderr).unwrap()),
        (
            Some(2),
            format!(
                "The tool cannot read the file absent.json: No such file or directory (os error 2). The tool reads a relative path from the directory {}. Give the path of a file that exists.\n",
                directory.display()
            )
        )
    );
}
