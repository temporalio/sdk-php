use crate::records::program;
use std::path::Path;
use twa::run::{Answer, check};

const PROJECT: [&str; 12] = [
    r#"{"function":{"name":"news/app.Newsletter","package":"news/app","origin":"own","file":"app/newsletter.go","line":3,"parameters":[["go.temporal.io/sdk/workflow.Context","go.temporal.io/sdk/internal.Context"],["string"]]}}"#,
    r#"{"function":{"name":"news/app.pick","package":"news/app","origin":"own","file":"app/newsletter.go","line":13,"parameters":[]}}"#,
    r#"{"function":{"name":"news/app.Preview","package":"news/app","origin":"own","file":"app/newsletter.go","line":20,"parameters":[["go.temporal.io/sdk/workflow.Context","go.temporal.io/sdk/internal.Context"]]}}"#,
    r#"{"function":{"name":"map range","package":"","origin":"standard"}}"#,
    r#"{"function":{"name":"os.Args","package":"os","origin":"standard","file":"os/proc.go","line":16}}"#,
    r#"{"function":{"name":"time.Now","package":"time","origin":"standard","file":"time/time.go","line":1343}}"#,
    r#"{"function":{"name":"go.temporal.io/sdk/workflow.IsReplaying","package":"go.temporal.io/sdk/workflow","origin":"module","file":"workflow/workflow.go","line":600}}"#,
    r#"{"call":{"caller":0,"name":"pick","line":4,"text":"\tsubject := pick()","target":{"functions":[1]}}}"#,
    r#"{"call":{"caller":0,"name":"workflow.IsReplaying","line":5,"text":"\tif !workflow.IsReplaying(ctx) {","target":{"functions":[6]}}}"#,
    r#"{"call":{"caller":1,"name":"map range","line":14,"text":"\tfor _, subject := range subjects {","target":{"functions":[3]}}}"#,
    r#"{"call":{"caller":1,"name":"os.Args","line":15,"text":"\t\treturn subject + os.Args[0]","target":{"functions":[4]}}}"#,
    r#"{"call":{"caller":1,"name":"time.Now","line":17,"text":"\treturn time.Now().String()","target":{"functions":[5]}}}"#,
];

const LIBRARY: [&str; 8] = [
    r#"{"function":{"name":"go statement","package":"","origin":"standard"}}"#,
    r#"{"function":{"name":"channel send","package":"","origin":"standard"}}"#,
    r#"{"function":{"name":"queue.Send","package":"queue","origin":"module","file":"queue.go","line":1}}"#,
    r#"{"function":{"name":"queue.Wait","package":"queue","origin":"module","file":"queue.go","line":5}}"#,
    r#"{"function":{"name":"queue.Names","package":"queue","origin":"module","file":"queue.go","line":9}}"#,
    r#"{"call":{"caller":0,"name":"queue.Send","line":21,"text":"queue.Send()","target":{"functions":[4]}}}"#,
    r#"{"call":{"caller":0,"name":"queue.Wait","line":22,"text":"queue.Wait()","target":{"functions":[5]}}}"#,
    r#"{"call":{"caller":0,"name":"queue.Names","line":23,"text":"queue.Names()","target":{"functions":[6]}}}"#,
];
const LIBRARY_CALLS: [&str; 3] = [
    r#"{"call":{"caller":4,"name":"go statement","line":2,"target":{"functions":[2]}}}"#,
    r#"{"call":{"caller":5,"name":"channel send","line":6,"target":{"functions":[3]}}}"#,
    r#"{"call":{"caller":6,"name":"map range","line":10,"target":{"functions":[1]}}}"#,
];

fn answer(records: &[&str]) -> Answer {
    let folder = Path::new("a folder without a baseline");
    check(folder, &program(records), false).expect("an answer")
}

#[test]
fn a_project_without_a_context_of_a_workflow_has_no_workflows() {
    let expected = Answer {
        text: "The project has no workflows.\n".to_string(),
        is_success: true,
    };
    assert_eq!(answer(&PROJECT[1..2]), expected);
}

#[test]
fn the_report_tells_what_a_construct_a_variable_and_a_function_do() {
    let text = "\
news/app.Newsletter is red
    app/newsletter.go:14 for _, subject := range subjects {
        in function news/app.pick
        calls map range
            map range (random order)
        app/newsletter.go:4 calls news/app.pick
    app/newsletter.go:15 return subject + os.Args[0]
        in function news/app.pick
        calls os.Args
            os.Args (the host)
        app/newsletter.go:4 calls news/app.pick
    app/newsletter.go:17 return time.Now().String()
        in function news/app.pick
        calls time.Now
            time.Now (time)
        app/newsletter.go:4 calls news/app.pick
    and has undecided lines
    app/newsletter.go:5 if !workflow.IsReplaying(ctx) {
        calls workflow.IsReplaying
            the answer is different in a replay: only a log can depend on it

Workflows: 2. Root functions: 1 red, 0 undecided, 1 green. Undecided lines: 1 new, 0 trusted. Red lines: 3 new, 0 trusted. Outdated entries: 0.
";
    let expected = Answer {
        text: text.to_string(),
        is_success: false,
    };
    assert_eq!(answer(&PROJECT), expected);
}

#[test]
fn the_report_tells_what_a_library_does() {
    let text = "\
news/app.Preview is undecided
    app/newsletter.go:21 queue.Send()
        calls queue.Send
            queue.Send: a library starts a goroutine here
        queue.go:2 calls go statement: a library starts a goroutine here
    app/newsletter.go:22 queue.Wait()
        calls queue.Wait
            queue.Wait: a library uses a channel here
        queue.go:6 calls channel send: a library uses a channel here
    app/newsletter.go:23 queue.Names()
        calls queue.Names
            queue.Names: a library goes over a map in random order here
        queue.go:10 calls map range: a library goes over a map in random order here

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 3 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    let expected = Answer {
        text: text.to_string(),
        is_success: false,
    };
    assert_eq!(
        answer(&[&PROJECT[2..4], &LIBRARY, &LIBRARY_CALLS].concat()),
        expected
    );
}
