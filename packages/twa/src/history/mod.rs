mod check;
mod commands;
mod explain;
mod failures;
mod payloads;
mod read;
mod record;
mod report;
mod tasks;

use crate::api::observed::Observed;
use crate::ast::Node;
use crate::compatible::undetermined;
use crate::error::{Error, Result};
use crate::model::Model;
use crate::options::ModelOptions;
use crate::project::Project;
use crate::{api, rules, tla};
use check::{Compared, compared};
use payloads::mark_nulls;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[cfg(test)]
pub(crate) use payloads::decoded;

const CONFIG: &str = "conform.cfg";

#[derive(Clone, Default)]
struct Reader {
    operations: HashMap<u64, (u64, String)>,
    names: HashMap<u64, String>,
    starts: HashMap<u64, String>,
    run_id: String,
    command_ids: HashMap<u64, String>,
    targets: HashMap<u64, String>,
    signal_namespaces: HashMap<u64, String>,
    child_namespaces: HashMap<String, String>,
    cancels: Vec<Cancel>,
    next: u64,
    tasks: usize,
    pending: Line,
    current: Line,
    lost: Vec<Line>,
    lines: Vec<Line>,
    messages: usize,
    protocol_from: Option<usize>,
    free_end: Option<usize>,
    updates: HashMap<String, String>,
    commands: Vec<Vec<(u64, String)>>,
    versions: Vec<(usize, String)>,
    effects: Vec<String>,
    outside_the_model: Vec<(u64, Error)>,
    failures: HashMap<u64, Observed>,
    worlds: Vec<String>,
}

#[derive(Clone, Default)]
struct Line {
    lost: bool,
    task: usize,
    events: Vec<u64>,
    batch: Vec<Value>,
    inputs: Vec<Value>,
}

#[derive(Clone)]
struct Cancel {
    scheduled: u64,
    task: usize,
    operation: u64,
    replies: Vec<u64>,
}

pub fn conform(project: &Project, class: &str, options: &ModelOptions, output: &Path, history: &Value) -> Result<Value> {
    let mut world = options.clone();
    let mut reader = match Reader::read(history, &mut world)? {
        Ok(reader) => reader,
        Err(verdict) => return Ok(verdict),
    };
    let model = Model::convert(project, class, &world)?;
    model.check_replay()?;
    reader.forget_unknown_results(&model.unknown)?;
    reader.find_worlds(project, &model, options)?;
    if !reader.signal_namespaces.is_empty() {
        for method in project.methods(class)? {
            for statement in &method.body {
                statement.any(&mut |node| {
                    if let Node::StaticMethod { name, arguments, .. } = node
                        && name == "newChildWorkflowStub"
                        && let Some(child) = arguments.first()
                        && let Ok(owner) = project.text(&child.value, class)
                        && let Ok(workflow) = project.workflow(&owner)
                    {
                        let mut namespace = String::new();
                        if let Some(options) = arguments.get(1) {
                            options.value.any(&mut |node| {
                                if let Node::Method { name, arguments, .. } = node
                                    && name == "withNamespace"
                                    && let Some(value) = arguments.first()
                                {
                                    namespace = project.text(&value.value, class).unwrap_or_default();
                                    return true;
                                }
                                false
                            });
                        }
                        reader
                            .child_namespaces
                            .entry(workflow.name)
                            .and_modify(|old| {
                                if old != &namespace {
                                    old.clear();
                                }
                            })
                            .or_insert(namespace);
                    }
                    false
                });
            }
        }
    }
    model.save(output)?;
    model.start_deadline();
    let name = format!("Replay{}", model.name);
    let effects = tla::sequence(reader.effects.drain(..));
    let replay = |reader: &Reader, answers: &[bool]| {
        let mut markers = reader.versions.iter().peekable();
        let versions = tla::sequence(reader.lines.iter().filter(|line| !line.lost).map_while(|line| {
            markers.peek()?;
            let mut values = "<<>>".to_owned();
            while let Some((_, marker)) = markers.next_if(|(task, _)| *task <= line.task) {
                values = format!("{marker} @@ {values}");
            }
            Some(values)
        }));
        let start = api::initial("", &model.module);
        let mut initial = format!("[versionMarkers |-> {versions}, childSequence |-> 0] @@ [Prepared({start}) EXCEPT !.replay = TRUE, !.effects = {effects}]");
        let mut run = "Runtime!Run(state, events)";
        if model.chooses {
            let answers = tla::sequence(answers.iter().map(|answer| tla::boolean(*answer).to_string()));
            initial = format!("[Runtime!Guessing({initial}) EXCEPT !.tape = {answers}]");
            run = "[Runtime!Run(state, events) EXCEPT !.answers = <<>>]";
        }
        let worlds = tla::sequence(reader.worlds.iter().cloned());
        format!(
            r#"---- MODULE {name} ----
EXTENDS {}
ReplayInit ==
    /\ state = {initial}
    /\ batch = <<>>

IsSent(operation) == operation.kind \notin {{"child", "childStart"}} \/ operation.status /= "cancelled"
HistoryId(id) == 1 + Cardinality({{i \in DOMAIN state.operations : i < id /\ IsSent(state.operations[i])}})
HistoryWorlds == {worlds}
HistoryError(error) ==
    LET same == {{i \in DOMAIN HistoryWorlds : HistoryWorlds[i] \in {{error, error.previous}}}}
    IN IF same = {{}} THEN Throwable(error.class, error.message, error.previous) ELSE [class |-> error.class, world |-> CHOOSE i \in same : TRUE]
HistoryEvent(e) == IF e.event = "reply" THEN Runtime!Reply(HistoryId(e.id), e.ok, IF e.ok THEN Runtime!ReplyValue(e) ELSE HistoryError(Runtime!ReplyValue(e))) ELSE e

ReplayNext ==
    \/ \E events \in Runtime!Batches(state) :
        /\ state' = {run}
        /\ batch' = [i \in DOMAIN events |-> HistoryEvent(events[i])]
    \/ \E id \in Runtime!Losable(state) : \E permits \in Runtime!Permissions(state, id) :
        /\ state' = Runtime!Lose(state, id, permits)
        /\ batch' = <<[event |-> "lost", id |-> HistoryId(id)]>>
    \/ Idle
====
"#,
            model.name
        )
    };
    let path = output.join(format!("{name}.tla"));
    let module = replay(&reader, &[]);
    std::fs::write(&path, &module)?;
    let mut null = "PhpNull".to_string();
    for event in reader.lines.iter().flat_map(|line| &line.batch) {
        let text = event.to_string();
        while text.contains(&null) {
            null.push('_');
        }
    }
    while model.module.contains(&null) || module.contains(&null) {
        null.push('_');
    }
    for event in reader.lines.iter_mut().flat_map(|line| &mut line.batch) {
        mark_nulls(event, &null);
    }
    std::fs::write(
        output.join(CONFIG),
        format!("INIT ReplayInit\nNEXT ReplayNext\nCONSTANTS\n    Null = {null}\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n"),
    )?;
    let mut scripts: Vec<Vec<bool>> = vec![vec![]];
    let mut furthest = Value::Null;
    let mut stopped = None;
    while let Some(script) = scripts.pop() {
        let module = |reader: &Reader| replay(reader, &script);
        match compared(&model, output, &name, reader.clone(), &module, options)? {
            Compared::Cut(loops) => stopped = Some(loops),
            Compared::NeedsAnswer => scripts.extend([false, true].map(|answer| [script.as_slice(), &[answer]].concat())),
            Compared::Verdict(verdict) if verdict["conforms"] != false => return Ok(verdict),
            Compared::Verdict(verdict) => {
                if verdict["task"].as_u64() > furthest["task"].as_u64() {
                    furthest = verdict;
                }
            }
        }
    }

    Ok(stopped.map_or(furthest, |loops| undetermined(format!("The history needs a round that the model does not run. {}", rules::stopped(&loops)))))
}
