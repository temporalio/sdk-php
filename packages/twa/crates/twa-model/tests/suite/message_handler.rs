use crate::checker::{Model, Size};
use crate::graph::{Program, named};
use crate::php::{self, Php};
use crate::read::routines;
use twa_ir::engine::ContextId;
use twa_ir::graph::FunctionId;
use twa_model::export::{Entry, export};

const WORLD: &str = include_str!("../worlds/message_handler.tla");
const GRAPH: &str = include_str!("../graphs/message_handler.txt");
const JOB: &str = "Entry(\"jobName\", \"jobName\")";

fn model(name: &str, messages: u32, operations: u32) -> Model {
    let nodes = format!("<<Entry(\"totalNumNodes\", 1), {JOB}>>");
    let job = format!("<<{JOB}>>");
    let entries = [
        (39, "workflow", None, Some("<<Entry(\"state\", Null), Entry(\"testContinueAsNew\", TRUE)>>".into())),
        (6, "signal", Some("(\"start_cluster\" :> <<>>)".into()), None),
        (8, "signal", Some("(\"shutdown_cluster\" :> <<>>)".into()), None),
        (40, "update", Some(format!("(\"assign_nodes_to_job\" :> <<{nodes}>>)")), Some(nodes)),
        (41, "update", Some(format!("(\"delete_job\" :> <<{job}>>)")), Some(job)),
    ];
    let program = Program::new(routines(GRAPH, named), php::effect);
    let bound = program.engine("MessageHandlerWorkflow", &entries.each_ref().map(|entry| entry.0)).bound();
    let context = |function| (0..).zip(bound.routines()).find(|(_, own)| own.key.function == FunctionId(function)).map(|(context, _)| ContextId(context));
    let entries = entries.map(|(function, kind, message, argument)| Entry {
        kind,
        condition: message.map(|message| format!("message = {message}")).unwrap_or_default(),
        context: context(function).unwrap(),
        arguments: ["[object |-> 1]".to_string()].into_iter().chain(argument).collect(),
    });

    let world = WORLD.replace("@BOUND@", &operations.to_string()).replace("MaxMessages == 1", &format!("MaxMessages == {messages}"));

    Model::new(name, &world, &export(&bound, &entries, &Php))
}

#[test]
fn size() {
    assert_eq!(model("message-handler-1-2", 1, 2).size(), Size { distinct: 18, generated: 80, depth: 5 });
    assert_eq!(model("message-handler-1-3", 1, 3).size(), Size { distinct: 48, generated: 371, depth: 6 });
    assert_eq!(model("message-handler-1-4", 1, 4).size(), Size { distinct: 111, generated: 623, depth: 7 });
    assert_eq!(model("message-handler-1-5", 1, 5).size(), Size { distinct: 309, generated: 2_648, depth: 8 });
    assert_eq!(model("message-handler-1-6", 1, 6).size(), Size { distinct: 714, generated: 4_268, depth: 9 });
}

#[test]
fn size_with_two_messages() {
    assert_eq!(model("message-handler-2-3", 2, 3).size(), Size { distinct: 821, generated: 6_356, depth: 7 });
}

#[test]
fn verdicts() {
    let model = model("message-handler-verdicts", 2, 3);

    assert_eq!(model.verdict("BeforeTheBound"), "invariant");
    assert_eq!(model.verdict("NoErrorIsAssumed"), "invariant");
    assert_eq!(model.verdict("StandardCanFinish"), "invariant");
    assert_eq!(model.verdict("StandardFinishes"), "ok");
    assert_eq!(model.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(model.verdict("StandardNoPhpError"), "ok");
    assert_eq!(model.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(model.verdict("StandardStarts1"), "invariant");
    assert_eq!(model.verdict("StandardStarts2"), "invariant");
    assert_eq!(model.verdict("StandardStarts3"), "invariant");
}
