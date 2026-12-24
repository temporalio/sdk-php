use super::difference::difference;
use super::{Earlier, RUNTIME, VALUES};
use crate::api::{self};
use crate::error::{Error, Result};
use crate::model::{BEFORE_THE_BOUND, cut_loops, is_limit};
use crate::sites::Definitions;
use crate::{Model, parse_value, rules, tla};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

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

pub(super) fn compare(earlier: Earlier, mut later: Model, directory: &Path) -> Result<Value> {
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

pub(super) fn invalid_trace() -> Error {
    Error::Project("The model checker returned an invalid trace.".into())
}

pub(crate) fn undetermined(message: String) -> Value {
    json!({"verdict": "undetermined", "message": message})
}
