use crate::records::program;
use twa::graph::Colour::{self, Green, NotKnown, PossiblyRed, Red};
use twa::graph::{FunctionId, spread};

const FUNCTIONS: [&str; 24] = [
    r#"{"function":{"name":"app.Run","package":"app","origin":"own","file":"run.go","line":1,"parameters":[["go.temporal.io/sdk/workflow.Context"],["func()"]]}}"#,
    r#"{"function":{"name":"time.Now","package":"time","origin":"standard","file":"time.go","line":1}}"#,
    r#"{"function":{"name":"app.Run:4","package":"app","origin":"own","file":"run.go","line":4,"container":0}}"#,
    r#"{"function":{"name":"app.Run:5","package":"app","origin":"own","file":"run.go","line":5,"container":0}}"#,
    r#"{"function":{"name":"go.temporal.io/sdk/workflow.Go","package":"go.temporal.io/sdk/workflow","origin":"module","file":"w.go","line":1}}"#,
    r#"{"function":{"name":"go.temporal.io/sdk/workflow.SideEffect","package":"go.temporal.io/sdk/workflow","origin":"module","file":"w.go","line":2}}"#,
    r#"{"function":{"name":"(app.Clock).Now","package":"app","origin":"own","file":"clock.go","line":1,"interface":"app.Clock","implementations":[7,8]}}"#,
    r#"{"function":{"name":"(app.System).Now","package":"app","origin":"own","file":"clock.go","line":2}}"#,
    r#"{"function":{"name":"(app.Fixed).Now","package":"app","origin":"own","file":"clock.go","line":3}}"#,
    r#"{"function":{"name":"(error).Error","package":"","origin":"standard","interface":"error","implementations":[7]}}"#,
    r#"{"function":{"name":"(app.Empty).Run","package":"app","origin":"own","file":"clock.go","line":4,"interface":"app.Empty","implementations":[]}}"#,
    r#"{"function":{"name":"sort.Slice","package":"sort","origin":"standard","file":"sort.go","line":1}}"#,
    r#"{"function":{"name":"http.Serve","package":"http","origin":"standard","file":"http.go","line":1}}"#,
    r#"{"function":{"name":"yaml.Marshal","package":"yaml","origin":"module","file":"yaml.go","line":1}}"#,
    r#"{"function":{"name":"(go.temporal.io/sdk/internal.Selector).AddFuture","package":"go.temporal.io/sdk/internal","origin":"module","file":"w.go","line":3,"interface":"go.temporal.io/sdk/internal.Selector","implementations":[15]}}"#,
    r#"{"function":{"name":"(*go.temporal.io/sdk/internal.selectorImpl).AddFuture","package":"go.temporal.io/sdk/internal","origin":"module","file":"w.go","line":4}}"#,
    r#"{"function":{"name":"go statement","package":"","origin":"standard"}}"#,
    r#"{"function":{"name":"google.golang.org/protobuf/proto.Clone","package":"google.golang.org/protobuf/proto","origin":"module","file":"merge.go","line":1}}"#,
    r#"{"function":{"name":"go.temporal.io/sdk/workflow.IsReplaying","package":"go.temporal.io/sdk/workflow","origin":"module","file":"w.go","line":5}}"#,
    r#"{"function":{"name":"(app.One).Now","package":"app","origin":"own","file":"clock.go","line":5,"interface":"app.One","implementations":[7]}}"#,
    r#"{"function":{"name":"broken.Load","package":"broken","origin":"own","file":"broken.go","line":1}}"#,
    r#"{"function":{"name":"map range","package":"","origin":"standard"}}"#,
    r#"{"function":{"name":"maps.Keys:12.9","package":"maps","origin":"standard","file":"iter.go","line":12}}"#,
    r#"{"function":{"name":"slices.Sorted","package":"slices","origin":"standard","file":"iter.go","line":1}}"#,
];

const CALLS: [&str; 8] = [
    r#"{"call":{"caller":2,"name":"time.Now","line":4,"target":{"functions":[1]}}}"#,
    r#"{"call":{"caller":7,"name":"time.Now","line":2,"target":{"functions":[1]}}}"#,
    r#"{"call":{"caller":4,"name":"go statement","line":1,"target":{"functions":[16]}}}"#,
    r#"{"call":{"caller":5,"name":"time.Now","line":2,"target":{"functions":[1]}}}"#,
    r#"{"call":{"caller":11,"name":"less","line":1,"target":{"parameters":[[11,1]]}}}"#,
    r#"{"call":{"caller":12,"name":"(app.Clock).Now","line":1,"target":{"functions":[6]}}}"#,
    r#"{"call":{"caller":12,"name":"hook","line":2,"target":{"unknown":"field"}}}"#,
    r#"{"call":{"caller":17,"name":"time.Now","line":1,"target":{"functions":[1]}}}"#,
];

fn colour_with(record: &str) -> Colour {
    let program = program(&[&FUNCTIONS, &CALLS[..], &[record]].concat());
    let infected = program.infected_functions();
    spread(&program.graph, &infected).colour(FunctionId::new(0))
}

fn colour_of_a_call(target: &str) -> Colour {
    colour_with(&format!(
        r#"{{"call":{{"caller":0,"name":"f","line":9,"target":{target}}}}}"#
    ))
}

fn colour_of_a_given(function: u32, value: &str) -> Colour {
    colour_with(&format!(
        r#"{{"call":{{"caller":0,"name":"f","line":9,"target":{{"functions":[{function}]}},"arguments":[{{"position":1,{value}}}]}}}}"#
    ))
}

#[test]
fn a_call_of_an_infected_function_is_red() {
    assert_eq!(colour_of_a_call(r#"{"functions":[1]}"#), Red);
    assert_eq!(colour_of_a_call(r#"{"functions":[2]}"#), Red);
    assert_eq!(colour_of_a_call(r#"{"functions":[16]}"#), Red);
    assert_eq!(colour_of_a_call(r#"{"functions":[3]}"#), Green);
    assert_eq!(colour_of_a_call("{}"), Green);
}

#[test]
fn a_construct_is_red_in_own_code_only() {
    let colour_of = |function: u32, construct: u32| {
        let call = |caller: u32, function: u32| {
            format!(
                r#"{{"call":{{"caller":{caller},"name":"f","line":9,"target":{{"functions":[{function}]}}}}}}"#
            )
        };
        colour_with(&[call(0, function), call(function, construct)].join("\n"))
    };
    let [own, standard, module] = [3, 11, 13];
    for construct in [16, 21, 22] {
        assert_eq!(colour_of(own, construct), Red);
        assert_eq!(colour_of(standard, construct), Green);
        assert_eq!(colour_of(module, construct), NotKnown);
    }
}

#[test]
fn a_library_cannot_call_an_interface_without_a_type() {
    let call =
        r#"{"call":{"caller":0,"name":"yaml.Marshal","line":9,"target":{"functions":[13]}}}"#;
    let inside =
        r#"{"call":{"caller":13,"name":"(app.Empty).Run","line":9,"target":{"functions":[10]}}}"#;
    assert_eq!(colour_with(&[call, inside].join("\n")), Green);
}

#[test]
fn a_loop_over_a_map_that_a_library_gives_is_not_known() {
    let colour_of = |caller: u32| {
        let call =
            r#"{"call":{"caller":0,"name":"yaml.Marshal","line":9,"target":{"functions":[13]}}}"#;
        let given = format!(
            r#"{{"call":{{"caller":{caller},"name":"sort.Slice","line":9,"target":{{"functions":[11]}},"arguments":[{{"position":1,"functions":[22]}}]}}}}"#
        );
        colour_with(&[call, &given].join("\n"))
    };
    assert_eq!(colour_of(0), Red);
    assert_eq!(colour_of(13), NotKnown);
}

#[test]
fn an_ignored_call_has_no_row() {
    let ignored = r#"{"call":{"caller":0,"name":"time.Now","line":9,"target":{"functions":[1]},"ignored":true}}"#;
    assert_eq!(colour_with(ignored), Green);
}

#[test]
fn a_closed_package_and_a_clean_function_have_no_rows() {
    assert_eq!(colour_of_a_call(r#"{"functions":[4]}"#), Green);
    assert_eq!(colour_of_a_call(r#"{"functions":[17]}"#), Green);
}

#[test]
fn the_sdk_runs_a_function_that_it_gets() {
    assert_eq!(colour_of_a_given(4, r#""functions":[2]"#), Red);
    assert_eq!(colour_of_a_given(4, r#""functions":[3]"#), Green);
    assert_eq!(colour_of_a_given(4, r#""unknown":"field""#), NotKnown);
    assert_eq!(colour_of_a_given(14, r#""functions":[2]"#), Red);
}

#[test]
fn a_side_effect_does_not_run_its_function_in_the_workflow() {
    assert_eq!(colour_of_a_given(5, r#""functions":[2]"#), Green);
    assert_eq!(colour_of_a_given(5, r#""unknown":"field""#), Green);
}

#[test]
fn an_interface_method_has_the_methods_of_its_types() {
    assert_eq!(colour_of_a_call(r#"{"functions":[6]}"#), PossiblyRed);
    assert_eq!(colour_of_a_call(r#"{"functions":[19]}"#), Red);
    assert_eq!(colour_of_a_call(r#"{"functions":[10]}"#), NotKnown);
    assert_eq!(colour_of_a_given(4, r#""functions":[6]"#), PossiblyRed);
}

#[test]
fn a_clean_interface_method_has_only_itself() {
    assert_eq!(colour_of_a_call(r#"{"functions":[9]}"#), Green);
    assert_eq!(colour_of_a_call(r#"{"functions":[14]}"#), Green);
}

#[test]
fn a_value_that_is_not_known_is_undecided() {
    let codes = ["value", "field", "result", "element", "channel"];
    let colours = codes.map(|code| colour_of_a_call(&format!(r#"{{"unknown":"{code}"}}"#)));
    assert_eq!(colours, [NotKnown; 5]);
}

#[test]
fn a_function_that_the_sdk_gives_is_clean() {
    assert_eq!(colour_of_a_call(r#"{"results":[[4,1]]}"#), Green);
    assert_eq!(colour_of_a_call(r#"{"results":[[13,0]]}"#), NotKnown);
    assert_eq!(colour_of_a_call(r#"{"results":[[4,1],[13,0]]}"#), NotKnown);
}

#[test]
fn a_question_about_the_replay_is_undecided() {
    assert_eq!(colour_of_a_call(r#"{"functions":[18]}"#), NotKnown);
}

#[test]
fn a_standard_function_runs_its_parameter() {
    assert_eq!(colour_of_a_given(11, r#""functions":[2]"#), Red);
    assert_eq!(colour_of_a_given(11, r#""functions":[3]"#), Green);
}

#[test]
fn a_call_that_is_not_known_inside_the_standard_library_is_no_undecided_line() {
    assert_eq!(colour_of_a_call(r#"{"functions":[12]}"#), Green);
}

#[test]
fn a_stored_function_is_no_line() {
    let places = ["field", "element", "channel", "interface", "value"];
    let colours = places.map(|place| {
        colour_with(&format!(
            r#"{{"stored":{{"caller":0,"into":"{place}","line":9,"value":{{"functions":[2]}}}}}}"#
        ))
    });
    assert_eq!(colours, [Green; 5]);
}

#[test]
fn the_sdk_runs_a_function_in_a_field_of_its_own() {
    let colour_of = |into: &str, package: &str| {
        colour_with(&format!(
            r#"{{"stored":{{"caller":0,"into":"{into}","package":"{package}","line":9,"value":{{"functions":[2]}}}}}}"#
        ))
    };
    assert_eq!(colour_of("field", "go.temporal.io/sdk/internal"), Red);
    assert_eq!(colour_of("interface", "go.temporal.io/sdk/internal"), Red);
    assert_eq!(colour_of("field", "app"), Green);
}

#[test]
fn a_result_is_all_that_the_function_returns() {
    let colour_of = |values: &[&str]| {
        let call = r#"{"call":{"caller":0,"name":"f","line":9,"target":{"results":[[8,1]]}}}"#;
        let returned = values.iter().map(|value| {
            format!(
                r#"{{"stored":{{"caller":8,"into":"result","position":1,"line":3,"value":{value}}}}}"#
            )
        });
        let records: Vec<_> = returned.chain([call.to_string()]).collect();
        colour_with(&records.join("\n"))
    };
    let (red, clean) = (r#"{"functions":[2]}"#, r#"{"functions":[3]}"#);
    assert_eq!(colour_of(&[]), NotKnown);
    assert_eq!(colour_of(&[red]), Red);
    assert_eq!(colour_of(&[clean, "{}"]), Green);
    assert_eq!(colour_of(&[clean, red]), PossiblyRed);
    assert_eq!(colour_of(&[clean, r#"{"unknown":"field"}"#]), NotKnown);
    assert_eq!(colour_of(&[clean, r#"{"parameters":[[8,0]]}"#]), NotKnown);
    assert_eq!(colour_of(&[clean, r#"{"results":[[8,1]]}"#]), Green);
}

#[test]
fn a_function_that_sorts_does_not_depend_on_the_order() {
    assert_eq!(colour_of_a_given(23, r#""functions":[2]"#), Green);
    assert_eq!(colour_of_a_given(23, r#""functions":[22]"#), Green);
}

#[test]
fn a_function_of_a_package_with_an_error_is_undecided() {
    let error = r#"{"error":{"package":"broken","text":"undefined: price"}}"#;
    let call = r#"{"call":{"caller":0,"name":"f","line":9,"target":{"functions":[20]}}}"#;
    assert_eq!(colour_with(call), Green);
    assert_eq!(colour_with(&[error, call].join("\n")), NotKnown);
}
