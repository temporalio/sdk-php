use twa::ir::{
    Argument, Call, Function, Ir, Origin, PackageError, Place, Stored, Unknown, Value, read,
};

const HEADER: &str = r#"{"ir":1,"language":"go"}"#;
const MAIN: &str =
    r#"{"function":{"name":"app.main","package":"app","origin":"own","file":"main.go","line":3}}"#;

fn read_lines(lines: &[&str]) -> Result<Ir, String> {
    read(lines.join("\n").as_bytes()).map_err(|error| error.to_string())
}

fn to(functions: &[u32]) -> Value {
    Value {
        functions: functions.to_vec(),
        ..Value::default()
    }
}

fn function(name: &str, package: &str, origin: Origin) -> Function {
    Function {
        name: name.to_string(),
        package: package.to_string(),
        origin,
        file: None,
        line: 0,
        container: None,
        parameters: vec![],
        interface: None,
        implementations: None,
    }
}

#[test]
fn the_functions() {
    let ir = read_lines(&[
        HEADER,
        r#"{"function":{"name":"app.Run","package":"app","origin":"own","file":"run.go","line":12,"parameters":[["app.Context","go.temporal.io/sdk/internal.Context"],["string"]]}}"#,
        r#"{"function":{"name":"app.Run:15","package":"app","origin":"own","file":"run.go","line":15,"container":0,"parameters":[]}}"#,
        r#"{"function":{"name":"(io.Writer).Write","package":"io","origin":"standard","interface":"hash.Hash","implementations":[0,1]}}"#,
        r#"{"function":{"name":"map range","package":"","origin":"standard"}}"#,
        r#"{"function":{"name":"yaml.Marshal","package":"yaml","origin":"module"}}"#,
    ]);
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let functions = vec![
        Function {
            file: Some("run.go".to_string()),
            line: 12,
            parameters: vec![
                names(&["app.Context", "go.temporal.io/sdk/internal.Context"]),
                names(&["string"]),
            ],
            ..function("app.Run", "app", Origin::Own)
        },
        Function {
            file: Some("run.go".to_string()),
            line: 15,
            container: Some(0),
            ..function("app.Run:15", "app", Origin::Own)
        },
        Function {
            interface: Some("hash.Hash".to_string()),
            implementations: Some(vec![0, 1]),
            ..function("(io.Writer).Write", "io", Origin::Standard)
        },
        function("map range", "", Origin::Standard),
        function("yaml.Marshal", "yaml", Origin::Module),
    ];
    let expected = Ir {
        functions,
        ..Ir::default()
    };
    assert_eq!(ir, Ok(expected));
}

#[test]
fn the_calls() {
    let ir = read_lines(&[
        HEADER,
        r#"{"call":{"caller":0,"name":"job.run","line":18,"text":"job.run(f)","target":{"unknown":"field"},"arguments":[{"position":1,"functions":[0],"parameters":[[0,2]],"results":[[0,1]]}],"ignored":true}}"#,
        r#"{"call":{"caller":0,"name":"run","line":19,"target":{}}}"#,
        MAIN,
    ]);
    let call = Call {
        caller: 0,
        name: "job.run".to_string(),
        line: 18,
        text: Some("job.run(f)".to_string()),
        target: Value {
            unknown: Some(Unknown::Field),
            ..Value::default()
        },
        arguments: vec![Argument {
            position: 1,
            value: Value {
                parameters: vec![(0, 2)],
                results: vec![(0, 1)],
                ..to(&[0])
            },
        }],
        ignored: true,
    };
    let empty = Call {
        caller: 0,
        name: "run".to_string(),
        line: 19,
        text: None,
        target: Value::default(),
        arguments: vec![],
        ignored: false,
    };
    assert_eq!(ir.map(|ir| ir.calls), Ok(vec![call, empty]));
}

#[test]
fn the_stored_functions_and_the_errors() {
    let ir = read_lines(&[
        HEADER,
        MAIN,
        r#"{"stored":{"caller":0,"into":"result","position":1,"package":"app","line":19,"text":"s.now = now","value":{"functions":[0]}}}"#,
        r#"{"error":{"package":"app","file":"main.go","line":30,"text":"undefined: price"}}"#,
        r#"{"error":{"package":"app","text":"no files"}}"#,
    ]);
    let ir = ir.expect("the records");
    let stored = Stored {
        caller: 0,
        into: Place::Result,
        position: 1,
        package: Some("app".to_string()),
        line: 19,
        text: Some("s.now = now".to_string()),
        value: to(&[0]),
        ignored: false,
    };
    let error = |file: Option<&str>, line, text: &str| PackageError {
        package: "app".to_string(),
        file: file.map(str::to_string),
        line,
        text: text.to_string(),
    };
    let errors = [
        error(Some("main.go"), Some(30), "undefined: price"),
        error(None, None, "no files"),
    ];
    assert_eq!(ir.stored, [stored]);
    assert_eq!(ir.errors, errors);
}

#[test]
fn a_wrong_record_is_an_error_with_its_line() {
    let error = |lines: &[&str]| read_lines(lines).err().unwrap_or_default();
    assert_eq!(error(&[]), "the IR is empty");
    assert_eq!(
        error(&[r#"{"ir":2,"language":"go"}"#]),
        "line 1 of the IR: the version is 2, and twa reads 1"
    );
    assert_eq!(
        error(&[HEADER, MAIN, r#"{"function":{"name":"app.Run"}}"#]),
        "line 3 of the IR: missing field `package` at line 1 column 30"
    );
    assert_eq!(
        error(&[HEADER, r#"{"type":{}}"#]),
        "line 2 of the IR: unknown variant `type`, expected one of `function`, `call`, `stored`, `error` at line 1 column 7"
    );
    assert_eq!(
        error(&[
            HEADER,
            r#"{"call":{"caller":0,"name":"f","line":1,"target":{},"arguments":[{"position":0,"method":3}]}}"#,
        ]),
        "line 2 of the IR: unknown field `method` at line 1 column 90"
    );
    assert_eq!(
        error(&[HEADER, MAIN, MAIN, &MAIN[..20]]),
        "line 4 of the IR: EOF while parsing a value at line 1 column 20"
    );
}

#[test]
fn a_number_without_a_function_is_an_error_with_its_line() {
    let error = |line| read_lines(&[HEADER, line, MAIN]).err();
    let expected = Some("line 2 of the IR: there is no function 1".to_string());
    let lines = [
        r#"{"call":{"caller":1,"name":"f","line":1,"target":{}}}"#,
        r#"{"call":{"caller":0,"name":"f","line":1,"target":{"functions":[1]}}}"#,
        r#"{"call":{"caller":0,"name":"f","line":1,"target":{"parameters":[[1,0]]}}}"#,
        r#"{"call":{"caller":0,"name":"f","line":1,"target":{},"arguments":[{"position":0,"functions":[1]}]}}"#,
        r#"{"call":{"caller":0,"name":"f","line":1,"target":{"results":[[1,0]]}}}"#,
        r#"{"stored":{"caller":0,"into":"result","line":1,"value":{"functions":[1]}}}"#,
    ];
    assert_eq!(lines.map(error), [(); 6].map(|()| expected.clone()));
    let interface = r#"{"function":{"name":"(app.Clock).Now","package":"app","origin":"own","implementations":[2]}}"#;
    let expected = Some("line 2 of the IR: there is no function 2".to_string());
    assert_eq!(error(interface), expected);
}
