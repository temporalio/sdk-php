use crate::api::{self, failures::Questions};
use crate::ast::At;
use crate::children;
use crate::error::{ACTIVITY_STUB, Error, Result, read_file};
use crate::model::{BEFORE_THE_BOUND, Positions, cut_loops, is_limit, senders};
use crate::options::Standard;
use crate::sites::Definitions;
use crate::tla;
use crate::{Arguments, Model, ModelOptions, Project, parse_value, rules};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PRODUCT: &str = r#"---- MODULE Product ----
EXTENDS PhpValues
VARIABLES a, b, batch
A == INSTANCE Earlier WITH state <- a
B == INSTANCE Later WITH state <- b

SideEffect(c) == c.command = "SideEffect"
LastPart(name) ==
    LET dots == {i \in 1..Len(name) : SubSeq(name, i, i) = "."}
    IN IF dots = {} \/ Len(name) \in dots THEN name
       ELSE LET last == CHOOSE i \in dots : \A j \in dots : j <= i
            IN SubSeq(name, last + 1, Len(name))

OperationPosition(s, id) == Cardinality({i \in DOMAIN s.operations : i < id})
Target(s, id) ==
    LET op == s.operations[id]
    IN <<OperationPosition(s, id), op.kind, IF op.kind \in {"activity", "child"} THEN LastPart(op.name) ELSE op.name>>

CommandKey(s, c) ==
    <<c.command, IF c.command = "Cancel" THEN [i \in DOMAIN c.ids |-> Target(s, c.ids[i])]
                 ELSE IF c.command = "SignalExternalWorkflow" THEN <<c.name, IF "child" \in DOMAIN c THEN <<"child", OperationPosition(s, c.child)>> ELSE <<"external", c.workflow>>>>
                 ELSE IF c.command = "ExecuteActivity" THEN <<LastPart(c.name), IF "activityId" \in DOMAIN c THEN c.activityId ELSE "">>
                 ELSE IF c.command = "ExecuteChildWorkflow" THEN <<LastPart(c.name), IF "workflowId" \in DOMAIN c THEN <<"explicit", c.workflowId>> ELSE <<"generated", c.childNumber>>>>
                 ELSE IF c.command = "ExecuteNexusOperation" THEN <<c.service, c.name>>
                 ELSE IF "name" \in DOMAIN c THEN c.name ELSE "">>

IsSent(s, c) ==
    c.command /= "Cancel" \/ \E i \in DOMAIN c.ids :
        LET op == s.operations[c.ids[i]] IN op.kind /= "nexusStart" /\ (op.kind = "nexus" => op.cancellation /= "Abandon")

RECURSIVE Flatten(_)
Flatten(groups) == IF groups = <<>> THEN <<>> ELSE Head(groups) \o Flatten(Tail(groups))
CommandKeys(s) ==
    LET Command(c) == IF c.command = "NewTimer" THEN c.id \in DOMAIN s.operations ELSE c.command \notin {"Ack", "CompleteWorkflow", "ContinueAsNew"} /\ IsSent(s, c)
        commands == SelectSeq(Flatten(s.commands), Command)
    IN [i \in DOMAIN commands |-> CommandKey(s, commands[i])]

IsCut == FALSE

LaterId(id) == CHOOSE i \in DOMAIN b.operations : OperationPosition(b, i) = OperationPosition(a, id)
Translate(event) ==
    IF event.event = "reply" THEN B!Runtime!Reply(LaterId(event.id), event.ok, A!Runtime!ReplyValue(event))
    ELSE event
Ended == [b EXCEPT !.commands = <<>>]
HasNothingToCompare(earlier) == earlier.status = "stuck" \/ B!Runtime!Closed(b)

Init ==
    /\ a = [childSequence |-> 0] @@ A!Prepared(A!Runtime!Initial)
    /\ b = [childSequence |-> 0] @@ B!Prepared(B!Runtime!Initial)
    /\ batch = <<>>
Next ==
    \/ \E e \in IF IsCut THEN {} ELSE A!Runtime!Batches(a) :
        LET earlier == A!Runtime!Run(a, e)
            effects == SelectSeq(Flatten(earlier.commands), SideEffect)
            replay == [b EXCEPT !.replay = TRUE, !.versions = earlier.versions, !.effects = effects]
        IN /\ a' = earlier
           /\ batch' = e
           /\ b' = IF HasNothingToCompare(earlier) THEN Ended ELSE B!Runtime!Run(replay, [i \in DOMAIN e |-> Translate(e[i])])
    \/ \E id \in A!Runtime!Losable(a) : A!Lose(id) /\ b' = B!Runtime!Lose(b, LaterId(id), TRUE)
    \/ UNCHANGED <<a, b, batch>>

Spec == Init /\ [][Next]_<<a, b, batch>>
StateKey == <<a, b>>
BeforeTheBound == A!BeforeTheBound /\ ~IsCut
CommandsMatch == IsCut \/ a.status = "stuck" \/ (b.unsupportedVersion = <<>> /\ CommandKeys(a) = CommandKeys(b))
EndMatch == IsCut \/ a.status \notin {"completed", "continued"} \/ a.status = b.status
Match == CommandsMatch /\ EndMatch
OpenMatch == A!Runtime!Closed(a) \/ CommandsMatch
====
"#;

const INITIAL_STATES: &str = "Init ==
    /\\ a = [childSequence |-> 0] @@ A!Prepared(A!Runtime!Initial)
    /\\ b = [childSequence |-> 0] @@ B!Prepared(B!Runtime!Initial)
";
const GUESSING_STATES: &str = "Question(definitions, choice) ==
    LET place == <<choice.file, choice.line, choice.condition>>
    IN <<choice.condition, IF place \\in DOMAIN definitions THEN definitions[place] ELSE <<>>>>
Occurrence(questions, i) == <<questions[i], Cardinality({k \\in 1..i : questions[k] = questions[i]})>>
Occurrences(definitions, choices) ==
    LET questions == [i \\in DOMAIN choices |-> Question(definitions, choices[i])]
    IN [i \\in DOMAIN choices |-> Occurrence(questions, i)]
IsShared(x, y) == x = y /\\ x[1][2] /= <<>>
SharesConditions(x, y) ==
    LET earlier == Occurrences(EarlierDefinitions, x)
        later == Occurrences(LaterDefinitions, y)
    IN \\E i \\in DOMAIN x, j \\in DOMAIN y : IsShared(earlier[i], later[j])
HasEqualData(x, y) ==
    LET earlier == Occurrences(EarlierDefinitions, x)
        later == Occurrences(LaterDefinitions, y)
    IN \\A i \\in DOMAIN x, j \\in DOMAIN y : IsShared(earlier[i], later[j]) => x[i].answer = y[j].answer

Init ==
    /\\ a = A!Runtime!Guessing([childSequence |-> 0] @@ A!Prepared(A!Runtime!Initial))
    /\\ b = B!Runtime!Guessing([childSequence |-> 0, assumesEqualData |-> FALSE] @@ B!Prepared(B!Runtime!Initial))
";
const EARLIER_RUN: &str = "        LET earlier == A!Runtime!Run(a, e)
";
const EARLIER_RUNS: &str = "        LET earliers == A!Runtime!Runs(a, e) IN
        \\E i \\in DOMAIN earliers :
        LET earlier == [earliers[i] EXCEPT !.choices = <<>>]
";
const LATER_RUN: &str = "        IN /\\ a' = earlier
           /\\ batch' = e
           /\\ b' = IF HasNothingToCompare(earlier) THEN Ended ELSE B!Runtime!Run(replay, [i \\in DOMAIN e |-> Translate(e[i])])
";
const LATER_RUNS: &str =
    "            laters == IF HasNothingToCompare(earlier) THEN <<Ended>> ELSE B!Runtime!Runs(replay, [position \\in DOMAIN e |-> Translate(e[position])])
        IN \\E j \\in {j \\in DOMAIN laters : HasEqualData(earliers[i].choices, laters[j].choices)} :
           /\\ a' = [earlier EXCEPT !.cut = @ \\cup laters[j].cut]
           /\\ batch' = e \\o earliers[i].choices \\o laters[j].choices
           /\\ b' = [laters[j] EXCEPT !.choices = <<>>, !.assumesEqualData = @ \\/ SharesConditions(earliers[i].choices, laters[j].choices)]
";
const NEXT: &str = "Next ==
";
const EQUAL_NEXT: &str = "Step ==
";
const SPECIFICATION: &str = "Spec == Init";
const EQUAL_SPECIFICATION: &str = "Next == (b.unsupportedVersion = <<>> /\\ CommandKeys(a) = CommandKeys(b) /\\ Step) \\/ UNCHANGED <<a, b, batch>>

Spec == Init";
const NEVER_CUT: &str = "IsCut == FALSE";
const CUT_BY_A_LOOP: &str = "IsCut == a.cut /= {}";
const LAST_CHECK: &str = "OpenMatch == A!Runtime!Closed(a) \\/ CommandsMatch
";
const CERTAIN_CHECKS: &str = "Guessed == a.guessed \\/ b.guessed
CertainMatch == Guessed \\/ Match
CertainOpenMatch == Guessed \\/ OpenMatch
AssumesNoEqualData == ~b.assumesEqualData
";

const EQUAL_DATA: &str =
    "The versions get equal data that the model does not know. The same condition text has the same answer in both versions of one workflow task.";

fn product(chooses: bool, earlier: &Definitions, later: &Definitions) -> String {
    if !chooses {
        return PRODUCT.into();
    }
    let table = |name: &str, definitions: &Definitions| {
        let shared = definitions
            .iter()
            .filter_map(|(place, texts)| Some((place, texts.iter().map(|text| text.as_deref().map(tla::string)).collect::<Option<Vec<_>>>()?)));
        let entries = shared.map(|(place, texts)| format!("({place} :> {})", tla::sequence(texts)));
        format!("{name} ==\n    {}\n", entries.reduce(|table, entry| format!("{table} @@\n    {entry}")).unwrap_or_else(|| "<<>>".into()))
    };
    let states = format!("{}{}{GUESSING_STATES}", table("EarlierDefinitions", earlier), table("LaterDefinitions", later));

    let certain_checks = format!("{LAST_CHECK}{CERTAIN_CHECKS}");
    let guesses = [
        (NEXT, EQUAL_NEXT),
        (SPECIFICATION, EQUAL_SPECIFICATION),
        (INITIAL_STATES, &states),
        (EARLIER_RUN, EARLIER_RUNS),
        (LATER_RUN, LATER_RUNS),
        (NEVER_CUT, CUT_BY_A_LOOP),
        (LAST_CHECK, &certain_checks),
    ];

    guesses.iter().fold(PRODUCT.into(), |product: String, (old, new)| product.replacen(old, new, 1))
}

struct Archive(PathBuf);

impl Drop for Archive {
    fn drop(&mut self) {
        children::remove(&self.0);
    }
}

impl Project {
    pub fn compatible_against(project: &Path, reference: &str, class: &str, world: ModelOptions, directory: &Path) -> Result<Value> {
        let repository = children::output(Command::new("git").arg("-C").arg(project).args(["rev-parse", "--show-toplevel", "--show-prefix"]))?;
        if !repository.status.success() {
            return Err(Error::Project(format!("The directory {} is not in a git repository.", project.display())));
        }
        let paths = String::from_utf8(repository.stdout).map_err(|err| Error::Project(err.to_string()))?;
        let (root, prefix) = paths.split_once('\n').ok_or_else(|| Error::Project("Cannot read the git repository path.".into()))?;
        let prefix = prefix.trim_end_matches(['\n', '/']);
        let missing = || Error::Project(format!("The class {class} does not exist at {reference}."));
        let resolve = |name: &str| children::output(Command::new("git").current_dir(root).args(["rev-parse", "--verify", "--end-of-options", name]));
        let tree = format!("{reference}^{{tree}}");
        let revision = resolve(&format!("{tree}:{prefix}"))?;
        if !revision.status.success() {
            if !prefix.is_empty() && resolve(&tree)?.status.success() {
                return Err(missing());
            }
            return Err(Error::Project(format!("The git ref {reference} does not exist.")));
        }
        let source = String::from_utf8_lossy(&revision.stdout);
        let snapshot = Archive(children::directory("against")?);
        let mut archive = children::spawn(
            Command::new("git").current_dir(root).args(["archive", "--format=tar", source.trim()]).stdout(Stdio::piped()).stderr(Stdio::null()),
        )?;
        let extracted = children::output(Command::new("tar").current_dir(&snapshot.0).args(["-xf", "-"]).stdin(archive.stdout.take().unwrap()));
        let archived = archive.wait()?;
        let extracted = extracted?;
        if !archived.success() || !extracted.status.success() {
            return Err(Error::Project(format!("Cannot extract the git ref {reference}.")));
        }
        if !snapshot.0.join("composer.json").is_file() {
            return Err(missing());
        }
        symlink(project.canonicalize()?.join("vendor"), snapshot.0.join("vendor"))?;
        let earlier = Project::open(&snapshot.0)?;
        let later = Project::open(project)?;
        let class = &later.resolve(class)?;
        if !earlier.exists(class)? {
            return Err(missing());
        }
        compare_projects((&earlier, class), (&later, class), world, directory)
    }
}

pub fn compatible(project: &Project, old: &str, new: &str, world: ModelOptions, directory: &Path) -> Result<Value> {
    compare_projects((project, old), (project, new), world, directory)
}

fn compare_projects(old: (&Project, &str), new: (&Project, &str), world: ModelOptions, directory: &Path) -> Result<Value> {
    let mut earlier = earlier_model(old.0, old.1, world.clone())?;
    let later = later_model(&earlier, new.0, new.1)?;
    if later.questions != Questions::default() {
        earlier = earlier_model(old.0, old.1, ModelOptions { questions: later.questions.clone(), ..world })?;
    }

    compare(earlier, later, directory)
}

const FORMAT: u64 = 1;
const VALUES: &str = include_str!("../runtime/PhpValues.tla");
const RUNTIME: &str = include_str!("../runtime/WorkflowRuntime.tla");

fn runtime_hash() -> String {
    let hash = VALUES.bytes().chain([0]).chain(RUNTIME.bytes()).fold(0xcbf29ce484222325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3));
    format!("{hash:016x}")
}

#[derive(serde::Deserialize)]
struct Earlier {
    options: ModelOptions,
    arguments: Arguments,
    results: IndexMap<String, Vec<Value>>,
    #[serde(default)]
    unknown: Vec<String>,
    #[serde(default)]
    positions: Positions,
    #[serde(default)]
    definitions: Definitions,
    module: String,
    config: String,
    chooses: bool,
    #[serde(skip)]
    late: bool,
}

fn remove_checks(world: &mut ModelOptions) {
    world.invariants.clear();
    world.properties.clear();
    world.rules.clear();
    world.standard = Standard::Switch(false);
}

fn check_foreign_ids(model: &Model) -> Result<()> {
    model.check_replay()?;
    match model.foreign_ids.first() {
        Some((file, line)) => {
            let at = At { file: file.as_str().into(), line: *line, span: 0..0 };
            Err(Error::refused(&at, "Unsupported activity ID of a stub that a foreign builder makes", &ACTIVITY_STUB))
        }
        None => Ok(()),
    }
}

fn earlier_model(project: &Project, class: &str, mut options: ModelOptions) -> Result<Earlier> {
    remove_checks(&mut options);
    options.matcher_keys = true;
    let model = Model::build(project, class, &options, None, "Earlier", false).map_err(|error| Error::Project(format!("Cannot convert {class}. {error}")))?;
    check_foreign_ids(&model).map_err(|error| Error::Project(format!("Cannot convert {class}. {error}")))?;
    Ok(Earlier {
        options,
        arguments: model.arguments,
        results: model.results,
        unknown: model.unknown,
        positions: model.positions,
        definitions: model.definitions,
        module: model.module,
        config: model.config,
        chooses: model.chooses,
        late: model.late,
    })
}

impl Project {
    pub fn snapshot(&self, class: &str, file: &Path, options: Option<&Path>) -> Result<usize> {
        let options: Value = match options {
            Some(path) => serde_json::from_slice(&read_file(path)?).map_err(|error| Error::Project(error.to_string()))?,
            None => json!({}),
        };
        let mut world: ModelOptions = serde_json::from_value(options.clone()).map_err(|error| Error::Project(error.to_string()))?;
        world.seconds = None;
        world.questions = Questions::each();
        let earlier = earlier_model(self, class, world)?;
        let arguments = match earlier.arguments {
            Arguments::List(values) => Value::Array(values),
            Arguments::Named(values) => json!(values),
        };
        let snapshot = json!({
            "format": FORMAT, "runtime": runtime_hash(), "class": class, "options": options,
            "arguments": arguments, "results": earlier.results, "unknown": earlier.unknown, "positions": earlier.positions, "definitions": earlier.definitions, "module": earlier.module, "config": earlier.config, "chooses": earlier.chooses
        });
        fs::write(file, snapshot.to_string())?;
        Ok(earlier.positions.len())
    }

    pub fn compatible_snapshot(file: &Path, project: &Path, class: &str, directory: &Path, default_seconds: u64) -> Result<Value> {
        let path = file.display();
        let invalid = || Error::Project(format!("The file {path} is not a snapshot of twa."));
        let snapshot: Value = serde_json::from_slice(&read_file(file)?).map_err(|_| invalid())?;
        let format = snapshot["format"].as_u64().ok_or_else(invalid)?;
        if format != FORMAT {
            return Err(Error::Project(format!("The snapshot {path} has the format {format}, and this version reads the format {FORMAT}.")));
        }
        if !snapshot["class"].is_string() || !snapshot["runtime"].is_string() {
            return Err(invalid());
        }
        if snapshot["runtime"] != runtime_hash() {
            return Err(Error::Project(format!("The snapshot {path} comes from another version of twa. Make it again.")));
        }
        let mut earlier: Earlier = serde_json::from_value(snapshot).map_err(|_| invalid())?;
        remove_checks(&mut earlier.options);
        earlier.options.seconds.get_or_insert(default_seconds);
        let later = Project::open(project)?;
        let later = later_model(&earlier, &later, &later.resolve(class)?)?;
        compare(earlier, later, directory)
    }
}

fn later_model(earlier: &Earlier, project: &Project, new: &str) -> Result<Model> {
    let world = ModelOptions { arguments: earlier.arguments.clone(), matcher_keys: true, ..earlier.options.clone() };
    let operations = earlier.results.clone().into_iter().chain(earlier.unknown.iter().map(|name| (name.clone(), vec![]))).collect();
    let later =
        Model::build(project, new, &world, Some(&operations), "Later", true).map_err(|error| Error::Project(format!("Cannot convert {new}. {error}")))?;
    check_foreign_ids(&later).map_err(|error| Error::Project(format!("Cannot convert {new}. {error}")))?;

    Ok(later)
}

fn compare(earlier: Earlier, mut later: Model, directory: &Path) -> Result<Value> {
    later.late |= earlier.late;
    later.start_deadline();
    let positions = (&earlier.positions, &later.positions);
    fs::create_dir_all(directory)?;
    fs::write(directory.join("PhpValues.tla"), VALUES)?;
    fs::write(directory.join("WorkflowRuntime.tla"), RUNTIME)?;
    fs::write(directory.join("Earlier.cfg"), earlier.config)?;
    let (earlier_start, later_start) = (api::initial("A!", &earlier.module), api::initial("B!", &later.module));
    fs::write(directory.join("Earlier.tla"), earlier.module)?;
    fs::write(directory.join("Later.tla"), &later.module)?;
    let chooses = earlier.chooses || later.chooses;
    let (matches, open_matches) = if chooses { ("CertainMatch", "CertainOpenMatch") } else { ("Match", "OpenMatch") };
    fs::write(
        directory.join("Product.tla"),
        product(chooses, &earlier.definitions, &later.definitions).replace("A!Runtime!Initial", &earlier_start).replace("B!Runtime!Initial", &later_start),
    )?;
    let first = later.invariant(directory, "Product", "Product", matches)?;
    let mut open = None;
    if first["status"] == "invariant" {
        let last = first["trace"].as_array().and_then(|trace| trace.last()).ok_or_else(invalid_trace)?;
        let earlier = parse_value(last["state"]["a"].as_str().ok_or_else(invalid_trace)?);
        let status = earlier["status"].as_str().ok_or_else(invalid_trace)?;
        if !matches!(status, "new" | "running") {
            open = Some(later.invariant(directory, "Product", open_matches, open_matches)?);
        }
    }
    let report = open.as_ref().unwrap_or(&first);
    if report["status"] == "invariant" {
        return difference(report, None, positions);
    }
    let mut limit = is_limit(report).then(|| later.limit_message(report, None));
    if limit.is_none() && (earlier.options.max_operations.is_some() || chooses) {
        let bound = later.invariant(directory, "Product", BEFORE_THE_BOUND, BEFORE_THE_BOUND)?;
        if is_limit(&bound) {
            limit = Some(later.limit_message(&bound, None));
        } else if let loops @ [_, ..] = cut_loops(&bound, "a").as_slice() {
            limit = Some(format!("The search found no difference. {}", rules::stopped(loops)));
        } else if let Some(n) = earlier.options.max_operations.filter(|_| bound["status"] == "invariant") {
            limit = Some(format!("The bound maxOperations = {n} stopped a run. Give a larger maxOperations."));
        }
    }
    if open.is_some() {
        let finished = limit.is_none() && (!chooses || later.invariant(directory, "Product", "OpenMatch", "OpenMatch")?["status"] == "ok");
        return difference(&first, Some(finished), positions);
    }
    if let Some(message) = limit {
        return Ok(undetermined(message));
    }
    if chooses {
        let guessed = later.invariant(directory, "Product", "Match", "Match")?;
        if is_limit(&guessed) {
            return Ok(undetermined(later.limit_message(&guessed, None)));
        }
        if guessed["status"] == "invariant" {
            let found = difference(&guessed, None, positions)?;
            let tasks = found["tasks"].as_array().into_iter().flatten();
            let choices: Vec<&Value> =
                tasks.flat_map(|task| task["batch"].as_array().into_iter().flatten()).filter(|event| event["event"] == "choice").collect();
            return Ok(undetermined(format!("{} {}", found["message"].as_str().unwrap_or_default(), rules::guessed(&choices))));
        }
    }
    let mut result = json!({"compatible": true, "states": first["distinct"]});
    if chooses && later.invariant(directory, "Product", "AssumesNoEqualData", "AssumesNoEqualData")?["status"] != "ok" {
        result["assumptions"] = json!([EQUAL_DATA]);
    }

    Ok(result)
}

pub(crate) fn undetermined(message: String) -> Value {
    json!({"verdict": "undetermined", "message": message})
}

fn invalid_trace() -> Error {
    Error::Project("The model checker returned an invalid trace.".into())
}

fn difference(report: &Value, open_finished: Option<bool>, (earlier_positions, later_positions): (&Positions, &Positions)) -> Result<Value> {
    let mut tasks = vec![];
    let mut message = None;
    for entry in report["trace"].as_array().ok_or_else(invalid_trace)?.iter().skip(1) {
        let state = &entry["state"];
        let batch = parse_value(state["batch"].as_str().ok_or_else(invalid_trace)?);
        if batch[0]["event"] == "lost" {
            continue;
        }
        let earlier = parse_value(state["a"].as_str().ok_or_else(invalid_trace)?);
        let later = parse_value(state["b"].as_str().ok_or_else(invalid_trace)?);
        if let Some(id) = later["unsupportedVersion"][0].as_str() {
            let version = &later["unsupportedVersion"][1];
            message = Some(format!("The new version does not support the version {version} of the change {id}."));
        }
        if later["status"] == "stuck" && message.is_none() {
            message = Some(stopped(&later["result"], tasks.len() + 1));
        }
        if let (Some(old @ ("completed" | "continued")), Some(new @ ("completed" | "continued" | "failed" | "cancelled"))) =
            (earlier["status"].as_str(), later["status"].as_str())
            && old != new
            && message.is_none()
        {
            message = Some(format!("The old run ends with status {old} and the new run ends with status {new} in workflow task {}.", tasks.len() + 1));
        }
        let show_numbers = earlier["childSequence"] != later["childSequence"] && earlier["childSequence"] != 0 && later["childSequence"] != 0;
        tasks.push(json!({
            "batch": batch,
            "earlier": commands(&earlier, earlier_positions, show_numbers),
            "later": commands(&later, later_positions, show_numbers)
        }));
    }
    let mut message = message.unwrap_or_else(|| format!("The new version sends other commands in the workflow task {}.", tasks.len()));
    if let Some(finished) = open_finished {
        let open = if finished { "No run that is open differs." } else { "The search did not finish for open runs." };
        message.push_str(&format!(" The difference is in the task that closes the old run. {open} The Go replayer rejects the closed history."));
    }
    Ok(json!({"compatible": false, "tasks": tasks, "message": message}))
}

fn stopped(error: &Value, task: usize) -> String {
    match (error["class"].as_str(), error["message"].as_str()) {
        (Some(class), Some(message)) => format!("The new version stops with the PHP error {class} in the workflow task {task}: {message}."),
        (Some(class), None) => format!("The new version stops with the PHP error {class} in the workflow task {task}."),
        _ => format!("The new version stops with the RoadRunner error undefined response in the workflow task {task}."),
    }
}

fn commands(state: &Value, positions: &Positions, show_numbers: bool) -> Vec<Value> {
    let operations: Vec<_> = match &state["operations"] {
        Value::Array(items) => items.iter().enumerate().map(|(i, op)| (i + 1, op)).collect(),
        Value::Object(items) => items.iter().map(|(id, op)| (id.parse::<usize>().unwrap(), op)).collect(),
        _ => vec![],
    };
    let position = |id: &Value| operations.iter().filter(|(i, _)| *i <= id.as_u64().unwrap() as usize).count();
    let mut keys = vec![];
    for group in state["commands"].as_array().into_iter().flatten() {
        for command in group.as_array().into_iter().flatten() {
            let kind = command["command"].as_str().unwrap_or_default();
            let at = |key: String| match senders(command, positions) {
                Some(sent) => json!({"command": key, "at": sent}),
                None => json!({"command": key}),
            };
            if kind == "Cancel" {
                for id in command["ids"].as_array().into_iter().flatten() {
                    let target = operations.iter().find(|(i, _)| id == *i).unwrap().1;
                    let operation = target["kind"].as_str().unwrap_or_default();
                    if operation == "nexusStart" || target["cancellation"] == "Abandon" {
                        continue;
                    }
                    let name = target["name"].as_str().unwrap_or_default();
                    let mut key = format!("Cancel {operation} {name}").trim_end().to_string();
                    if operations.iter().filter(|(_, op)| op["kind"] == operation && op["name"] == name).count() > 1 {
                        key.push_str(&format!(" #{}", position(id)));
                    }
                    keys.push(json!({"command": key}));
                }
            } else if kind == "NewTimer" {
                if operations.iter().any(|(id, _)| command["id"] == *id) {
                    keys.push(at(kind.into()));
                }
            } else if kind == "SignalExternalWorkflow" {
                let target = command["workflow"].as_str().map_or_else(|| format!("#{}", position(&command["child"])), Into::into);
                keys.push(at(format!("{kind} {} {target}", command["name"].as_str().unwrap())));
            } else if kind == "ExecuteNexusOperation" {
                keys.push(at(format!("{kind} {} {}", command["service"].as_str().unwrap(), command["name"].as_str().unwrap())));
            } else if show_numbers && let Some(number) = command["childNumber"].as_u64() {
                keys.push(at(format!("{kind} {} generated id #{number}", command["name"].as_str().unwrap())));
            } else if let Some(id) = command["activityId"].as_str().or_else(|| command["workflowId"].as_str()) {
                keys.push(at(format!("{kind} {} id {id}", command["name"].as_str().unwrap())));
            } else if !matches!(kind, "Ack" | "CompleteWorkflow" | "ContinueAsNew") {
                keys.push(at(match command["name"].as_str() {
                    Some(name) => format!("{kind} {name}"),
                    None => kind.to_string(),
                }));
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::given::Given;
    use crate::model::declared_messages;

    fn worlds(project: &Project, class: &str) -> Vec<ModelOptions> {
        let world = |options: Value| serde_json::from_value::<ModelOptions>(options).unwrap();
        let mut worlds = vec![];
        for options in [world(json!({})), world(json!({"alternatives": "types"})), world(json!({"cancellable": true, "maxOperations": 4}))] {
            let options = declared_messages(project, class, &options).map_or(options, |(messages, ..)| messages);
            let Ok(model) = Model::convert(project, class, &options) else { continue };
            let failures = model.operations().keys().map(|name| (name.clone(), vec![Given::default()])).collect();
            worlds.push(ModelOptions { failures, ..options.clone() });
            worlds.push(ModelOptions { results: model.results, ..options.clone() });
            worlds.push(options);
        }

        worlds
    }

    #[test]
    fn each_world_of_a_class_fits_the_same_class() {
        let mut refused = vec![];
        for directory in ["tests/php", "tests/php/audit", "tests/php/audit/world", "tests/php/audit/signals", "tests/php/audit/inputs"] {
            let project = Project::open(Path::new(directory)).unwrap();
            for class in project.workflows().unwrap().into_keys() {
                for world in worlds(&project, &class) {
                    let Ok(earlier) = earlier_model(&project, &class, world) else { continue };
                    if later_model(&earlier, &project, &class).is_err() && !refused.contains(&class) {
                        refused.push(class.clone());
                    }
                }
            }
        }
        let reads_a_side_effect_that_can_have_another_type =
            ["App\\Constructs\\UnknownIncrementWorkflow", "App\\Query\\StampWorkflow", "App\\Run\\UnknownValueWorkflow"];

        assert_eq!(refused, reads_a_side_effect_that_can_have_another_type);
    }
}
