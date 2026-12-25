use crate::real_sdk::{all_are, class_of, colours_with_the_sdk, real_sdk};
use twa::graph::Colour::{self, Green, Red};
use twa::graph::FunctionId;
use twa::php::{Project, Source};
use twa::temporal::BORDERS;

const PARAMETERS: &str =
    "array $xs, Copy $copy, Workflow\\Mutex $mutex, Workflow\\CancellationScopeInterface $scope";

const CALLS: [&str; 17] = [
    "Promise::map($xs, GIVEN)",
    "Promise::reduce($xs, GIVEN)",
    "Workflow::async(GIVEN)",
    "Workflow::asyncDetached(GIVEN)",
    "Workflow::await(GIVEN)",
    "Workflow::await($mutex, GIVEN)",
    "Workflow::awaitWithTimeout(5, GIVEN)",
    "Workflow::runLocked($mutex, GIVEN)",
    "Workflow::registerQuery('x', GIVEN)",
    "Workflow::registerSignal('x', GIVEN)",
    "Workflow::registerUpdate('x', GIVEN)",
    "Workflow::registerUpdate('x', fn() => 1, GIVEN)",
    "Workflow::registerDynamicSignal(GIVEN)",
    "Workflow::registerDynamicQuery(GIVEN)",
    "Workflow::registerDynamicUpdate(GIVEN)",
    "(new Workflow\\Saga())->addCompensation(GIVEN)",
    "$scope->onCancel(GIVEN)",
];

const KEEPS_ITS_RULE: &str = "sideEffect";

fn each_call_is(colour: Colour, given: &[&str]) {
    let lines = given
        .iter()
        .flat_map(|given| CALLS.map(|call| call.replace("GIVEN", given)));
    let lines: Vec<_> = lines.collect();
    let colours = colours_with_the_sdk(PARAMETERS, &lines);
    let different = lines.iter().zip(colours);
    let different = different.filter(|(_, found)| *found != Some(colour));
    assert_eq!(different.collect::<Vec<_>>(), []);
}

#[test]
fn an_infected_function_makes_each_call_red() {
    each_call_is(
        Red,
        &[
            "fn() => \\uniqid()",
            "function () { return \\uniqid(); }",
            "'uniqid'",
            "\\uniqid(...)",
            "[$copy, 'id']",
            "$copy->id(...)",
            "\\Closure::fromCallable('uniqid')",
        ],
    );
}

#[test]
fn a_clean_function_makes_each_call_green() {
    each_call_is(
        Green,
        &[
            "fn() => 1",
            "'strlen'",
            "\\strlen(...)",
            "[$copy, 'length']",
            "$copy->length(...)",
        ],
    );
}

#[test]
fn a_closure_is_called() {
    all_are(
        Red,
        "$client",
        &[
            "return new Temporal\\DataConverter\\ExternalStorage\\S3\\S3StorageDriver($client, fn() => \\uniqid())",
            "return new Temporal\\DataConverter\\ExternalStorage\\S3\\S3StorageDriver($client, \\uniqid(...))",
        ],
    );
}

#[test]
fn a_text_is_not_a_function() {
    all_are(
        Green,
        "$client, string $text",
        &[
            "return Workflow::executeActivity('date')",
            "return Workflow::executeChildWorkflow('uniqid')",
            "return Workflow::getVersion('time', 1, 2)",
            "return Workflow::registerSignal('uniqid', fn() => 1)",
            "return new Temporal\\DataConverter\\ExternalStorage\\S3\\S3StorageDriver($client, 'uniqid')",
            "return new Temporal\\DataConverter\\ExternalStorage\\S3\\S3StorageDriver($client, $text)",
        ],
    );
}

#[test]
fn a_side_effect_keeps_the_result() {
    all_are(
        Green,
        "Copy $copy",
        &[
            "return Workflow::sideEffect(fn() => \\uniqid())",
            "return Workflow::sideEffect($copy->id(...))",
            "return Workflow::sideEffect('uniqid')",
        ],
    );
}

#[test]
fn no_function_of_the_sdk_loses_a_given_function() {
    let files = real_sdk();
    let sources = files.iter().map(|(name, text)| Source {
        name: name.clone(),
        text: text.as_bytes().to_vec(),
    });
    let project = Project::read(sources.collect(), BORDERS).expect("Mago reads the SDK");
    let taken = files
        .iter()
        .flat_map(|(name, text)| functions_taken(name, text));
    let with_a_body = taken.filter_map(|(name, position)| {
        let function = project.find(&name)?;
        Some((name, position, function))
    });
    let with_a_body: Vec<_> = with_a_body.collect();
    let lost = with_a_body
        .iter()
        .filter(|(name, position, function)| {
            !calls_its_parameter(&project, *function, *position) && !name.ends_with(KEEPS_ITS_RULE)
        })
        .map(|(name, position, _)| (name.as_str(), *position));
    assert_eq!(lost.collect::<Vec<_>>(), []);
    assert!(with_a_body.len() > CALLS.len());
}

fn functions_taken(file: &str, text: &str) -> Vec<(String, u32)> {
    let class = class_of(file);
    let signatures = text.split(" function ").skip(1);
    let signatures = signatures.filter_map(|rest| rest.split_once('('));
    let parameters = signatures.flat_map(|(name, rest)| {
        let parameters = until_the_end(rest).split(',').enumerate();
        parameters.map(move |(position, parameter)| (name, position as u32, parameter))
    });
    parameters
        .filter(|(_, _, parameter)| {
            parameter.contains("callable") || parameter.contains("\\Closure")
        })
        .map(|(name, position, _)| (format!("{class}::{name}"), position))
        .collect()
}

fn until_the_end(rest: &str) -> &str {
    let mut open = 1;
    let end = rest.find(|character| {
        open += i32::from(character == '(') - i32::from(character == ')');
        open == 0
    });
    &rest[..end.expect("a list of parameters ends")]
}

fn calls_its_parameter(project: &Project, function: FunctionId, position: u32) -> bool {
    let calls = project.graph.calls_of(function).iter();
    let mut parameters = calls.flat_map(|call| &project.graph.call(*call).target.parameters);
    parameters.any(|parameter| parameter.function == function && parameter.position == position)
}
