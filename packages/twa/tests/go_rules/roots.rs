use crate::records::program;

fn roots(records: &[&str]) -> Vec<String> {
    let program = program(records);
    let roots = program.workflows.roots.keys();
    let roots: Vec<_> = roots
        .map(|root| program.graph.function(*root).name.clone())
        .collect();
    assert_eq!(program.workflows.count, roots.len());
    roots
}

#[test]
fn a_context_of_a_workflow_makes_a_root() {
    let records = [
        r#"{"function":{"name":"app.Run","package":"app","origin":"own","file":"run.go","line":1,"parameters":[["go.temporal.io/sdk/workflow.Context","go.temporal.io/sdk/internal.Context"],["string"]]}}"#,
        r#"{"function":{"name":"(*app.Mail).Send","package":"app","origin":"own","file":"run.go","line":2,"parameters":[["go.temporal.io/sdk/internal.Context"]]}}"#,
        r#"{"function":{"name":"app.Alias","package":"app","origin":"own","file":"run.go","line":3,"parameters":[["app.Context","go.temporal.io/sdk/workflow.Context","go.temporal.io/sdk/internal.Context"]]}}"#,
    ];
    assert_eq!(
        roots(&records),
        ["app.Run", "(*app.Mail).Send", "app.Alias"]
    );
}

#[test]
fn a_different_first_parameter_makes_no_root() {
    let records = [
        r#"{"function":{"name":"app.main","package":"app","origin":"own","file":"run.go","line":1}}"#,
        r#"{"function":{"name":"app.Load","package":"app","origin":"own","file":"run.go","line":2,"parameters":[["context.Context"],["go.temporal.io/sdk/workflow.Context"]]}}"#,
        r#"{"function":{"name":"app.Own","package":"app","origin":"own","file":"run.go","line":3,"parameters":[["app.Context"]]}}"#,
    ];
    assert_eq!(roots(&records), [""; 0]);
}

#[test]
fn a_function_without_a_body_or_a_name_is_no_root() {
    let records = [
        r#"{"function":{"name":"lib.Run","package":"lib","origin":"module","file":"run.go","line":1,"parameters":[["go.temporal.io/sdk/workflow.Context"]]}}"#,
        r#"{"function":{"name":"app.main:2","package":"app","origin":"own","file":"run.go","line":2,"container":0,"parameters":[["go.temporal.io/sdk/workflow.Context"]]}}"#,
        r#"{"function":{"name":"(app.Step).Run","package":"app","origin":"own","file":"run.go","line":3,"parameters":[["go.temporal.io/sdk/workflow.Context"]],"interface":"app.Step","implementations":[]}}"#,
    ];
    assert_eq!(roots(&records), [""; 0]);
}
