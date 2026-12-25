use super::lint;

#[test]
fn an_exit_ends_the_process() {
    assert_eq!(lint("exit", "#[WorkflowMethod] function run() {\nexit(1); } }"), ["3: end of the process exit"]);
}
