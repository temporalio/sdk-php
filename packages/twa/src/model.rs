use crate::api;
use crate::api::limits::{self, Limits};
use crate::api::{failures, getters};
use crate::ast::{At, ClassKind, Expr, Function, Hint, Kind as Statement, Node, Operator, Statement as Line};
use crate::audit::{CAN_FINISH, FINISHES};
use crate::breadth::Breadth;
use crate::cache::{self, Stop};
use crate::children::{self, charge, spent};
use crate::class_names::subclasses_named;
use crate::compiler::{Compiler, FORGOTTEN_BY_CONDITIONS, OPAQUE, PHP_ERROR, position_key};
use crate::error::{Action, Error, Result};
use crate::host::{Operation, State, Update, cpu_time};
use crate::options::{Alternatives, Arguments, Engine, ModelOptions, Standard};
use crate::project::{Project, is_dynamic_start, short_name};
use crate::property_values::{few_object_values, has_element, list_value, missing_values, object_values};
use crate::report::plain;
use crate::rules::{self, Call, Expression, Names, Rule, Test, Verdict};
use crate::run;
use crate::sites::{Definitions, Sites};
use crate::stopped_start::stopped_start;
use crate::tla;
use crate::types::{Environment, Kind, Objects, Type, Types, argument, variadic};
use crate::value::parse_value;
use indexmap::{IndexMap, IndexSet};
use serde::de::{Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const VALUES: &str = include_str!("../runtime/PhpValues.tla");
const RUNTIME: &str = include_str!("../runtime/WorkflowRuntime.tla");
const SPECIFICATION: &str = include_str!("specification.tla");
const HEADER: &str = "SPECIFICATION Spec\nCONSTANTS\n    Null = PhpNull\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n";
const STANDARD_NAMES: [&str; 32] = [
    "state",
    "batch",
    "Null",
    "Opaque",
    "Uninitialized",
    "Int",
    "Nat",
    "Seq",
    "Len",
    "Append",
    "Head",
    "Tail",
    "SubSeq",
    "SelectSeq",
    "IsFiniteSet",
    "Cardinality",
    "Print",
    "PrintT",
    "Assert",
    "JavaTime",
    "TLCGet",
    "TLCSet",
    "Permutations",
    "SortSeq",
    "ToString",
    "RandomElement",
    "Any",
    "TLCEval",
    "BOOLEAN",
    "STRING",
    "TRUE",
    "FALSE",
];
const RESERVED_MODULE_NAMES: &str = "Bags FiniteSets Integers Naturals Randomization Reals Sequences TLC TLCExt PhpValues WorkflowRuntime \
    BOOLEAN STRING TRUE FALSE BeforeTheBound BeforeTheLastMessage NoErrorIsAssumed Started_Cover conform StandardCanFinish StandardFinishes StandardNoOpenOperationAtTheEnd \
    StandardNoPhpError StandardHandlersFinishAtTheEnd StandardAwaitsAreYielded StandardFinishesAfterCancel StandardCleanupRunsAfterCancel \
    StandardCompensationsAllStart StandardNeverStops";
const STATE_LEVEL_GUARD: &str = "state = state";
const OTHER_NAME: &str = "other";
const MAX_READ_VALUES: u64 = 16;
const INITIAL: &str = "Runtime!Initial";
const PREPARED: &str = "Prepared(s) == s";
const RUN: &str = "Runtime!Run(state, events)";
const DELIVER: &str = "
    /\\ state' = Runtime!Run(state, events)
    /\\ batch' = events
";
const DELIVER_EACH_GUESS: &str = "
    LET runs == Runtime!Runs(state, events) IN
    \\E index \\in DOMAIN runs :
        /\\ state' = [runs[index] EXCEPT !.choices = <<>>]
        /\\ batch' = events \\o runs[index].choices
";
const GUESSED_RUN: &str = "[runs[index] EXCEPT !.choices = <<>>]";
const STANDARD_CASE: &str = "standard-checks";
const DESCRIBED: &str =
    "Described(failure, fields) == LET asked == DOMAIN fields \\cap Details IN IF asked = {} THEN failure ELSE [name \\in asked |-> fields[name]] @@ failure";
const NO_CLOSURE: &str = "[pc |-> \"\", up |-> 0, vars |-> <<>>]";
pub(crate) const BEFORE_THE_BOUND: &str = "BeforeTheBound";
const BEFORE_THE_LAST_MESSAGE: &str = "BeforeTheLastMessage";
const NO_ERROR_IS_ASSUMED: &str = "NoErrorIsAssumed";
const HOLDING: &str = "checks-that-hold";
const COVER: &str = "Started_Cover";
const CERTAIN: &str = "Check_Without_A_Guess";
const VIEW: &str = "VIEW StateKey\n";
const OUT_OF_MEMORY_EXIT: i32 = 255;
const PHP_VALUES: [&str; 5] = ["args", "result", "value", "message", "arguments"];
const CHECKER_ERROR: &str = "\nThis is an error of the model checker. Report it together with the workflow and the options.";
const OUT_OF_MEMORY_ERROR: &str = "java.lang.OutOfMemoryError";
const CHECKER_OUTPUT: &str = "checker.json";
const SAMPLED_REPORT: &str = "sampled.json";
const MEMORY_LIMIT: &str = "memory-limit";
const ASSERTION: &str = "The first argument of Assert evaluated to FALSE; the second argument was:\n";
const NO_CHECKER: &str = "no-checker";
const NO_PROGRESS_LIMIT: &str =
    "wall time limit, because the model checker used almost no processor time. Stop other programs on this computer, then run the command again.";
pub(crate) const MEMORY: u32 = 1024;
const TOOL_MEMORY: u64 = 64;
pub(crate) const MEGABYTE: u64 = 1024 * 1024;
const CHECKER_RESERVE: u64 = 128;
const THREAD_MEMORY: u64 = 256;
const MAX_THREADS: usize = 8;
const ENUM_CASES: usize = 4;
const CHECKER_MINIMUM: u64 = 2;
const TIME_LIMIT: &str = "time-limit";
const NO_PROGRESS: &str = "no-progress";
const WORKERS: &str = "1";
const SAME_TIME_LIMIT: f64 = 1.1;
const CONFORM_VIOLATES_AN_INVARIANT: i32 = 12;
const SAMPLE_DEPTHS: [usize; 5] = [128, 256, 512, 1024, 2048];
const SAMPLED_RUNS: u64 = 10;
const SEED: &str = "1";
const SAMPLED_TRACE: &str = "sampled.jsonl";
const NULL: &str = "PhpNull";
pub(crate) const STARTS: &str = "StandardStarts_";
pub(crate) const STOPPED: &str = "The check stopped at the ";
const POLL: Duration = Duration::from_millis(5);

pub(crate) const CANCELED_FAILURE: &str = "Temporal\\Exception\\Failure\\CanceledFailure";

type Messages = IndexMap<String, Vec<Vec<Value>>>;
type Results = IndexMap<String, Vec<Value>>;

struct Check {
    rule: String,
    name: String,
    definition: String,
    temporal: bool,
    holds: bool,
    failure: rules::Failure,
    verdict: Verdict,
    started: Option<String>,
    test: Option<Test>,
    without_a_guess: Option<String>,
}

#[derive(Default)]
struct Bounds {
    operations: Option<Value>,
    messages: Option<Value>,
}

enum Certainty {
    Same,
    Of(Rc<Value>),
    Guessed,
}

pub(crate) type Positions = IndexMap<String, Vec<String>>;

pub struct Model {
    pub name: String,
    pub module: String,
    pub config: String,
    checks: Vec<Check>,
    pub(crate) results: Results,
    pub(crate) unknown: Vec<String>,
    pub(crate) untyped: HashSet<String>,
    pub(crate) externals: HashSet<String>,
    pub(crate) arguments: Arguments,
    pub(crate) positions: Positions,
    cleanups: IndexMap<String, String>,
    shown: Vec<String>,
    max_operations: Option<usize>,
    pub(crate) foreign_ids: Vec<(String, u32)>,
    replay_errors: Vec<Error>,
    pub assumptions: Vec<String>,
    pub(crate) cancels: bool,
    pub(crate) handles_cancellation: bool,
    pub(crate) capped: Vec<String>,
    pub(crate) fixed_inputs: Vec<String>,
    pub(crate) chosen: Vec<String>,
    pub(crate) versioned: bool,
    minimum_versions: bool,
    start_values: bool,
    endless: bool,
    pub(crate) chooses: bool,
    pub(crate) questions: failures::Questions,
    pub(crate) limits: IndexMap<String, Vec<Limits>>,
    pub(crate) bounded_loops: Vec<String>,
    pub(crate) definitions: Definitions,
    never_waits: bool,
    max_messages: usize,
    is_unproven: bool,
    memory: u32,
    parallel_checks: u32,
    seconds: Option<u64>,
    without_sampling: bool,
    cache: Option<PathBuf>,
    deadline: Mutex<Option<Duration>>,
    pub(crate) late: bool,
}

#[derive(Serialize)]
pub struct Classed<'a, T> {
    pub class: &'a str,
    #[serde(flatten)]
    pub outcome: T,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Outcome {
    pub rule: String,
    pub check: String,
    pub passed: bool,
    pub verdict: Verdict,
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreached: Option<Value>,
    pub trace: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<usize>,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Step {
    pub status: Value,
    #[serde(deserialize_with = "trace_events")]
    pub events: Value,
    #[serde(deserialize_with = "trace_commands")]
    pub commands: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum EventName {
    Start,
    Signal,
    Update,
    Cancel,
    Reply,
    Lost,
    Choice,
}

#[derive(Deserialize, Serialize)]
pub(crate) enum CommandName {
    ExecuteActivity,
    ExecuteLocalActivity,
    NewTimer,
    ExecuteChildWorkflow,
    SignalExternalWorkflow,
    CancelExternalWorkflow,
    GetChildWorkflowExecution,
    ExecuteNexusOperation,
    GetNexusOperationStarted,
    SideEffect,
    Cancel,
    CompleteWorkflow,
    ContinueAsNew,
    Panic,
    UndefinedResponse,
    UpdateValidated,
    UpdateCompleted,
    Ack,
    UpsertWorkflowSearchAttributes,
    UpsertWorkflowTypedSearchAttributes,
    UpsertMemo,
}

#[derive(Deserialize)]
struct TraceEvent {
    event: EventName,
    #[serde(flatten)]
    fields: serde_json::Map<String, Value>,
}

#[derive(Deserialize)]
struct TraceCommand {
    command: CommandName,
    #[serde(flatten)]
    fields: serde_json::Map<String, Value>,
}

fn trace_events<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Value, D::Error> {
    let events = Vec::<TraceEvent>::deserialize(deserializer)?;
    Ok(sorted(events.into_iter().map(|event| named(event.fields, "event", json!(event.event))).collect()))
}

fn trace_commands<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Value, D::Error> {
    let commands = Vec::<TraceCommand>::deserialize(deserializer)?;
    Ok(sorted(commands.into_iter().map(|command| named(command.fields, "command", json!(command.command))).collect()))
}

fn named(mut fields: serde_json::Map<String, Value>, key: &str, name: Value) -> Value {
    fields.insert(key.into(), name);
    Value::Object(fields)
}

pub struct Cases {
    world: Model,
    cases: Vec<(String, Model)>,
    order: Vec<String>,
    without_failures: bool,
}

impl Cases {
    pub fn convert(project: &Project, class: &str, options: &ModelOptions) -> Result<Self> {
        let world = Model::convert(project, class, options)?;
        let effective = ModelOptions { results: world.results.clone(), ..options.clone() };
        let mut cases = vec![];
        for (name, case) in narrowed(&effective)? {
            let model = Model::build(project, class, &case, Some(&world.operations()), &module_name(class), false)?;
            if case.standard == Standard::Switch(true)
                && let Some(error) = standard_in_use(options.rules.keys(), model.checks.iter().map(|check| (&check.name, &check.definition)))
            {
                return Err(error);
            }
            cases.push((name, model));
        }

        Ok(Self { world, cases, order: options.rules.keys().cloned().collect(), without_failures: options.is_without_failures() })
    }

    pub fn check(&self, directory: &Path) -> Result<Vec<Outcome>> {
        let deadline = self.world.deadline();
        let mut outcomes = self.world.check_until(directory, deadline)?;
        for (name, model) in &self.cases {
            outcomes.extend(model.check_until(&directory.join(name), deadline)?);
        }
        sort(&mut outcomes, &self.order);
        if self.without_failures {
            undetermined_without_failures(&mut outcomes);
        }
        undetermined_with_chosen_results(&mut outcomes, &self.world.chosen);

        Ok(outcomes)
    }
}

fn undetermined_with_chosen_results(outcomes: &mut [Outcome], chosen: &[String]) {
    if chosen.is_empty() {
        return;
    }
    for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated) {
        let missing = match outcome.check.strip_prefix(STARTS) {
            Some(name) => format!("No run starts {name}"),
            None if outcome.check == CAN_FINISH => "No run of the workflow finishes".into(),
            None => continue,
        };
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!(
            "{missing} with the values that the tool chose for the result of {}. Give the option \"results\", or run `twa audit`, which gives more values.",
            chosen.join(" and of ")
        ));
    }
}

fn chosen_results(types: &Types, compiler: &Compiler, options: &ModelOptions) -> Result<Vec<String>> {
    let mut chosen = vec![];
    if options.alternatives == Some(Alternatives::Types) {
        return Ok(chosen);
    }
    for (name, kinds) in compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()) {
        for class in kinds.iter().filter(|kind| kind.kind == Kind::Object).filter_map(|kind| kind.class.as_deref()) {
            if !chosen.contains(name) && !missing_values(types, class, Breadth::Small)?.is_empty() {
                chosen.push(name.clone());
            }
        }
    }

    Ok(chosen)
}

pub(crate) fn undetermined_without_failures(outcomes: &mut [Outcome]) {
    let starts = || outcomes.iter().filter(|outcome| outcome.check.starts_with(STARTS));
    let mut started: Vec<&Outcome> = starts().filter(|outcome| outcome.verdict == Verdict::Holds).collect();
    if started.is_empty() {
        started = starts().collect();
    }
    let failures = started.iter().map(|outcome| format!("{}: [\"failed\"]", Value::from(&outcome.check[STARTS.len()..]))).collect::<Vec<_>>().join(", ");
    for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated && outcome.check.starts_with(STARTS)) {
        let name = &outcome.check[STARTS.len()..];
        outcome.message = Some(format!(
            "No run starts {name} in a world without failures. Give the option \"failures\", for example {{\"failures\": {{{failures}}}}}, or run `twa audit`, which gives a failure to each operation."
        ));
        outcome.verdict = Verdict::Undetermined;
    }
}

pub(crate) fn narrowed(options: &ModelOptions) -> Result<Vec<(String, ModelOptions)>> {
    let mut groups: Vec<(ModelOptions, Vec<String>)> = vec![];
    for (name, rule) in &options.rules {
        let Some(given) = &rule.given else {
            continue;
        };
        let case = given.narrow(options, &format!("the rule {name}"))?;
        match groups.iter_mut().find(|(options, _)| *options == case) {
            Some((_, names)) => names.push(name.clone()),
            None => groups.push((case, vec![name.clone()])),
        }
    }
    let mut cases = vec![];
    for (mut case, names) in groups {
        case.rules = names.iter().map(|name| (name.clone(), Rule { given: None, kind: options.rules[name].kind.clone() })).collect();
        cases.push((names[0].clone(), case));
    }
    if let Standard::Case { given } = &options.standard {
        cases.push((STANDARD_CASE.into(), ModelOptions { standard: Standard::Switch(true), ..given.narrow(options, "the standard checks")? }));
    }

    Ok(cases)
}

pub(crate) fn module_name(class: &str) -> String {
    let name = tla::identifier(short_name(class));
    let starts = name.strip_prefix("StandardStarts").is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
    if starts || RESERVED_MODULE_NAMES.split_whitespace().chain(tla::KEYWORDS.split_whitespace()).any(|reserved| reserved == name) {
        return format!("{name}Workflow");
    }

    name
}

pub(crate) fn sort(outcomes: &mut [Outcome], order: &[String]) {
    outcomes.sort_by_key(|outcome| order.iter().position(|name| *name == outcome.rule).unwrap_or(usize::MAX));
}

type Translated = (Model, Option<Sites>, BTreeSet<String>);

impl Model {
    pub(crate) fn operations(&self) -> Results {
        self.results.clone().into_iter().chain(self.unknown.iter().map(|name| (name.clone(), vec![]))).collect()
    }

    pub fn convert(project: &Project, class: &str, options: &ModelOptions) -> Result<Self> {
        Self::build(project, class, options, None, &module_name(class), false)
    }

    pub(crate) fn build(project: &Project, class: &str, options: &ModelOptions, world: Option<&Results>, name: &str, replay: bool) -> Result<Self> {
        let types = Types::new(project, options);
        types.instance.replace(class.into());
        loop {
            let translated = Self::translate(&types, class, options, world, name, replay);
            if !types.forget() {
                let (mut model, sites, callers) = translated?;
                model.definitions = sites.map(|sites| sites.definitions(&types, &callers)).unwrap_or_default();
                return Ok(model);
            }
        }
    }

    pub(crate) fn translate(types: &Types, class: &str, options: &ModelOptions, world: Option<&Results>, name: &str, replay: bool) -> Result<Translated> {
        let project = types.project;
        project.concrete(class)?;
        let deadline = options.seconds.map(|seconds| spent() + Duration::from_secs(seconds));
        let workflow = project.workflow(class)?;
        let mut compiler = Compiler::new(project, types, replay);
        compiler.questions = options.questions.clone();

        if let Some(name) = options.properties.keys().next().filter(|_| options.max_operations.is_some()) {
            return Err(Error::Project(format!("The property {name} does not work with maxOperations. Write it as a rule.")));
        }
        if options.batch_size == 0 {
            return Err(Error::Project("The option batchSize must be 1 or more.".into()));
        }
        let arguments: Vec<&Value> = options.arguments.tuples().into_iter().flat_map(|(_, values)| values).collect();
        let kinds: Vec<&rules::Kind> = options.rules.values().map(|rule| &rule.kind).collect();
        let values = [
            ("arguments", tla::without_floats(&json!(arguments))),
            ("results", json!(options.results)),
            ("signals", tla::without_floats(&json!(options.signals))),
            ("updates", tla::without_floats(&json!(options.updates))),
            ("rules", json!(kinds)),
        ];
        if let Some((option, number)) = values.iter().find_map(|(option, value)| Some((option, tla::outside_the_model(value)?))) {
            return Err(Error::Project(format!(
                "The option \"{option}\" contains the number {number}. The model has only integers from -{0} to {0}. Give the option \"engine\": \"run\".",
                tla::LARGEST_INTEGER
            )));
        }
        if let Arguments::Named(tuples) = &options.arguments {
            if tuples.is_empty() {
                return Err(Error::Project("The arguments have no tuple.".into()));
            }
            if let Some(name) = tuples.keys().find(|name| !tla::is_identifier(name)) {
                return Err(Error::Project(format!("The tuple name {name} is not an identifier.")));
            }
        }
        let registrations = project.registrations(class)?;
        let asked = asked_queries(&json!(kinds));
        let signals = workflow.messages(&registrations, "signal", options.signals.keys());
        let updates = workflow.messages(&registrations, "update", options.updates.keys());
        let mut handlers = vec![];
        let arguments = arguments_of(types, class, options, Engine::Model)?;
        for (tuple, arguments) in arguments.tuples() {
            let main = compiler.workflow(class, &workflow.handler, arguments)?;
            let condition = match tuple {
                Some(name) => format!("kind = \"workflow\" /\\ message.arguments = {}", tla::string(name)),
                None => "kind = \"workflow\"".into(),
            };
            handlers.push((condition, main));
        }
        let mut validators = vec![];
        let late = || deadline.is_some_and(|deadline| spent() >= deadline);
        for (name, arguments) in variants(&options.signals) {
            if late() {
                break;
            }
            let Some(method) = method(&workflow.signals, &signals, name, "signal")? else { continue };
            let handler = compiler.handler(class, method, arguments, "signal")?;
            handlers.push((format!("kind = \"signal\" /\\ message = {}", message(name, arguments)), handler));
        }
        for (name, arguments) in variants(&options.updates) {
            if late() {
                break;
            }
            let Some(method) = method(&workflow.updates, &updates, name, "update")? else { continue };
            let handler = compiler.handler(class, method, arguments, "update")?;
            handlers.push((format!("kind = \"update\" /\\ message = {}", message(name, arguments)), handler));
            if let Some((_, validator)) = workflow.validators.iter().find(|(other, _)| other == name) {
                let validator = compiler.validator(class, validator, arguments)?;
                validators.push((format!("message = {}", message(name, arguments)), validator));
            }
        }

        compiler.check_unknown_writes()?;
        compiler.forget_answers();
        let is_standard = options.standard == Standard::Switch(true);
        let mut is_unproven = is_standard && compiler.mark_unproven();
        let blocks = reachable(&mut compiler);
        compiler.check_arrays()?;
        let fields = compiler.fields(class)?;
        let (results, unknown, assumed) = results(types, class, &compiler, options, world)?;
        let mut capped = vec![];
        if options.alternatives == Some(Alternatives::Types) {
            let generated = compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()).flat_map(|(_, kinds)| kinds);
            let mut kinds: Vec<Type> = generated.cloned().collect();
            if options.arguments_omitted
                && let Some(method) = project.start_method(class)?
            {
                for parameter in &method.parameters {
                    let kind = types.declared(parameter.hint.as_ref())?;
                    if let (Kind::Object, Some(object)) = (kind.kind, kind.class.as_deref())
                        && project.is_own(object)
                    {
                        for (_, enumeration) in public_enums(project, types, object)? {
                            if project.cases(&enumeration)?.len() > ENUM_CASES && !capped.contains(&enumeration) {
                                capped.push(enumeration);
                            }
                        }
                    }
                    kinds.push(kind);
                }
            }
            for kind in &kinds {
                if let Some(enumeration) = many_cases(project, kind)?
                    && !capped.contains(&enumeration)
                {
                    capped.push(enumeration);
                }
            }
        }
        let mut fixed_inputs = vec![];
        if options.alternatives == Some(Alternatives::Types) {
            let generated = compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()).flat_map(|(_, kinds)| kinds);
            let mut inputs: Vec<Type> = generated.cloned().collect();
            if options.arguments_omitted
                && let Some(method) = project.start_method(class)?
            {
                for parameter in &method.parameters {
                    let declared = types.declared(parameter.hint.as_ref())?;
                    inputs.push(if parameter.variadic { variadic(declared, vec![]) } else { declared });
                }
            }
            for kind in inputs {
                let missing = match (kind.kind, kind.class.as_deref()) {
                    (Kind::Object, Some(object)) if project.is_own(object) => missing_values(types, object, options.breadth)?,
                    (Kind::Array, None) => vec![ARRAY_INPUT.to_string()],
                    _ => continue,
                };
                for input in missing {
                    if !fixed_inputs.contains(&input) {
                        fixed_inputs.push(input);
                    }
                }
            }
        }
        let chosen = chosen_results(types, &compiler, options)?;
        let mut cancels = compiler.scopes;
        for caught in compiler.caught.values() {
            cancels |= project.is_a(caught, CANCELED_FAILURE)?;
        }
        let names = Names {
            class,
            types: Some(types),
            classes: Some(types),
            operations: Some(world.unwrap_or(&results).keys().chain(&unknown).map(String::as_str).collect::<IndexSet<_>>().into_iter().collect()),
            fields: fields.iter().map(|(name, _)| name.as_str()).collect(),
            messages: signals.iter().chain(&updates).copied().collect(),
            updates: updates.clone(),
            queries: workflow.messages(&registrations, "query", &asked),
            received: RefCell::default(),
            queried: RefCell::default(),
            logged: Cell::default(),
            named: RefCell::default(),
            undelivered: rules::undelivered(&signals, &updates, options),
            origins: Some(&compiler.origins),
        };
        let bounded = options.max_operations.is_some() || !compiler.bounded_loops.is_empty();
        let mut rule_checks = rules::compile(&options.rules, &names, bounded)?;
        rule_checks.retain(|check| options.rules[&check.rule].given.is_none());
        let mut standard = if is_standard { rules::standard(&names, bounded, options.cancellable) } else { vec![] };
        if is_standard {
            standard.extend(compiler.awaits.then(rules::awaits));
            standard.extend((options.cancellable && !compiler.cleanups.is_empty()).then(|| rules::cleanup(compiler.cleanups.keys())));
            standard.extend(compiler.compensates.then(rules::compensations));
        }
        if let Some(names) = &options.only_checks {
            standard.push(rules::stops(compiler.chooses));
            standard.retain(|check| names.contains(&check.name));
        }
        if let Some(name) = &options.minimum_versions {
            standard.retain(|check| check.name == *name);
        }
        let mut queries = vec![];
        let mut observed = vec![];
        for (number, call) in (1..).zip(rules::queried(&rule_checks)) {
            let given = call.arguments.as_deref().unwrap_or_default();
            let answer = match workflow.queries.iter().find(|(name, _)| *name == call.name) {
                Some((_, method)) => format!("{{{}}}", compiler.query(class, &call.name, method, given)?),
                None if registrations.iter().any(|registration| registration.kind == "query" && registration.is_dynamic) => {
                    let value = compiler.registered_query(&call.name, given, true)?;
                    format!("IF s.registry.dynamicQuery = <<>> THEN {{}} ELSE {{LET closure == s.registry.dynamicQuery IN {value}}}")
                }
                None => "{}".into(),
            };
            let answer = if registrations.iter().any(|registration| registration.kind == "query" && !registration.is_dynamic) {
                let value = compiler.registered_query(&call.name, given, false)?;
                let name = tla::string(&call.name);
                format!("IF {name} \\in DOMAIN s.registry.queries THEN {{LET closure == s.registry.queries[{name}] IN {value}}} ELSE {answer}")
            } else {
                answer
            };
            queries.push(format!("Query{number}(s) == IF s.status \\in {{\"new\", \"stuck\"}} THEN {{}} ELSE {answer}"));
            observed.push(format!("({} :> Query{number}(s))", tla::string(&rules::label(call))));
        }
        is_unproven |= is_standard && compiler.mark_unproven();
        let mut initial = rules::initial(&rule_checks).unwrap_or_else(|| INITIAL.into());
        if standard.iter().any(|check| check.name == rules::CLEANUP_RUNS_AFTER_CANCEL) {
            compiler.add_field("rejected", "\"\"");
        }
        let mut specification;
        (specification, initial) = api::with_fields(SPECIFICATION.trim_end(), &initial, &compiler.extras);
        let mut run = RUN;
        let mut prepared = "s".to_string();
        if !workflow.abandoned.is_empty() {
            let handlers = workflow.abandoned.iter().map(|(kind, name)| tla::sequence([tla::string(kind), tla::string(name)]));
            prepared = format!("Runtime!Abandoning({prepared}, {})", tla::set(handlers));
        }
        if !registrations.is_empty() {
            let declared = tla::sequence(workflow.updates.iter().map(|(name, _)| tla::string(name)));
            prepared = format!("Runtime!Registering({prepared}, {declared})");
        }
        if prepared != "s" {
            initial = format!("Prepared({initial})");
            specification = specification.replacen(PREPARED, &format!("Prepared(s) == {prepared}"), 1);
        }
        if compiler.chooses {
            initial = format!("Runtime!Guessing({initial})");
            specification = specification.replacen(DELIVER, DELIVER_EACH_GUESS, 1);
            run = GUESSED_RUN;
        }
        specification = specification.replacen(INITIAL, &initial, 1);
        if !observed.is_empty() {
            queries.push(format!("Observed(s) == [queries |-> {}] @@ s", observed.join(" @@ ")));
            specification = specification.replacen(&initial, &format!("Observed({initial})"), 1).replacen(run, &format!("Observed({run})"), 1);
        }
        let mut parts = vec![format!("---- MODULE {name} ----\nEXTENDS PhpValues"), "VARIABLES state, batch\nRECURSIVE Recorded(_)".into()];
        parts.extend(subclasses(project, &compiler)?);
        parts.push(format!(
            "Details == {}",
            tla::set(
                compiler.questions.getters.union(&compiler.questions.shown).filter_map(|name| getters::find(name)).map(|getter| tla::string(getter.field))
            )
        ));
        parts.push(DESCRIBED.into());
        if compiler.chooses {
            parts.push(format!("{FORGOTTEN_BY_CONDITIONS} == {}", compiler.forgotten_by_conditions()));
        }
        parts.extend(compiler.routines.iter().map(|routine| routine.render()));
        parts.extend(compiler.conditions.iter().map(|(name, test)| format!("{name}(s, closure) == {test}")));
        parts.extend(blocks.iter().map(|block| compiler.blocks[block].render()));
        let programs = blocks.iter().map(|name| (format!("pc = {}", tla::string(name)), format!("{name}(s, c)")));
        parts.push(format!("Program(s, c) ==\n    LET pc == s.scopes[c].pc IN\n    {}", cases(programs, None)));
        let conditions = compiler.conditions.keys().map(|name| (format!("closure.pc = {}", tla::string(name)), format!("{name}(s, closure)")));
        parts.push(format!("Condition(s, closure) ==\n    {}", cases(conditions, Some("FALSE"))));
        parts.push(format!("Handler(kind, message) ==\n    {}", cases(handlers, (!registrations.is_empty()).then_some(NO_CLOSURE))));
        parts.push(format!("Validator(message) ==\n    {}", cases(validators, Some(NO_CLOSURE))));
        let externals: Vec<_> = compiler.externals.iter().filter(|name| !compiler.results.contains_key(*name)).cloned().collect();
        let values = results.iter().map(|(name, values)| (format!("name = {}", tla::string(name)), tla::set(values.iter().map(tla::literal))));
        let values = values.chain(unknown.iter().map(|name| (format!("name = {}", tla::string(name)), format!("{{{OPAQUE}}}"))));
        parts.push(format!("Results(name) ==\n    {}", cases(values, Some("{}"))));
        parts.push(format!(
            "Errors(name, limits) ==\n    {}",
            cases(errors(project, options, &mut compiler, results.keys().chain(&unknown).chain(&externals))?, Some("{}"))
        ));
        parts.push(format!("LostErrors(name, limits) ==\n    {}", cases(lost_errors(project, options, &compiler)?, Some("{}"))));
        parts.push(format!("Heap == {}", tla::sequence([tla::fields(&fields)])));
        parts.push(format!("Tuples == {}", tla::set(arguments.tuples().into_iter().filter_map(|(tuple, _)| tuple.map(tla::string)))));
        parts.push(format!("Signals == {}", events("signal", &options.signals)));
        parts.push(format!("Updates == {}", events("update", &options.updates)));
        parts.push(format!("MaxMessages == {}", options.max_messages));
        parts.push(format!("BatchSize == {}", options.batch_size));
        parts.push(format!("Cancellable == {}", tla::boolean(options.cancellable)));
        parts.push(format!("DeferredHandlerStart == {}", tla::boolean(options.flags.workflow_deferred_handler_start)));
        parts.push(format!("PropagateCancellation == {}", tla::boolean(options.flags.propagate_cancellation_to_new_scopes)));
        parts.push(format!("LostAttempts == {}", options.lost_attempts));
        parts.push(format!("MinimumVersions == {}", tla::boolean(options.minimum_versions.is_some())));
        let past_the_bound = options.max_operations.map_or_else(
            || tla::boolean(false).into(),
            |maximum| {
                format!("s.status \\in {{\"new\", \"running\"}} /\\ Cardinality({{id \\in DOMAIN s.operations : s.operations[id].kind \\notin {{\"childStart\", \"nexusStart\"}}}}) > {maximum}")
            },
        );
        parts.push(format!("Cut(s) == {}", if compiler.chooses { format!("s.cut /= {{}} \\/ ({past_the_bound})") } else { past_the_bound }));
        parts.extend(queries);
        parts.push(specification);
        parts.push("Recorded(s) == Runtime!Recorded(s)".into());
        if compiler.names_classes {
            parts.insert(2, subclasses_named(project, &throwables(&compiler), &parts)?);
        }
        let text = parts.join("\n");
        let mut defined = defined_names(&[&text, VALUES]);
        defined.insert(name.into());
        let owners: HashMap<String, String> =
            standard.iter().flat_map(|check| [(check.name.clone(), check.name.clone()), (check.definition.clone(), check.name.clone())]).collect();
        defined.extend(owners.keys().cloned());
        let mut checks = vec![];
        for check in rule_checks.into_iter().chain(standard) {
            parts.push(format!("{} == {}", check.definition, check.formula));
            let started = match &check.test {
                Test::Exists { test: Expression::Started(Call { name, arguments: None }), uncut: false } if !check.holds && !check.temporal => {
                    Some(name.clone())
                }
                _ => None,
            };
            let without_a_guess = compiler.chooses.then(|| check.without_a_guess());
            checks.push(Check {
                rule: check.rule,
                name: check.name,
                definition: check.definition,
                temporal: check.temporal,
                holds: check.holds,
                failure: check.failure,
                verdict: check.verdict,
                started,
                test: Some(check.test),
                without_a_guess,
            });
        }
        for (temporal, formulas) in [(false, &options.invariants), (true, &options.properties)] {
            for (name, formula) in formulas {
                if !tla::is_identifier(name) {
                    return Err(Error::Project(format!("The formula name {name} is not an identifier.")));
                }
                if !defined.insert(name.clone()) {
                    return Err(Error::Project(format!("The formula name {name} is already in use.")));
                }
                parts.push(format!("{name} == {STATE_LEVEL_GUARD} => ({formula})"));
                checks.push(Check {
                    rule: name.clone(),
                    name: name.clone(),
                    definition: name.clone(),
                    temporal,
                    holds: true,
                    failure: rules::Failure::Message(format!("The formula {name} is violated.")),
                    verdict: Verdict::Violated,
                    started: None,
                    test: None,
                    without_a_guess: compiler.chooses.then(|| rules::or_guessed(name, temporal)),
                });
            }
        }
        for rule in options.rules.keys() {
            for name in [rule.clone(), format!("{rule}Applies"), format!("{rule}Reaches")] {
                if !defined.insert(name.clone()) {
                    let owner = match (rule_of(&name, &options.rules), owners.get(&name)) {
                        (Some(base), _) => format!("the rule {base} defines it"),
                        (None, Some(check)) => format!("the standard check {check} defines it"),
                        (None, None) => owner(&name).into(),
                    };
                    return Err(name_in_use(&name, &owner));
                }
            }
        }
        parts.push("====\n".into());

        let shown =
            fields.into_iter().map(|(name, _)| name).filter(|name| types.property(class, name).is_ok_and(|kind| kind.objects == Objects::None)).collect();
        let start_values = has_start_values(options, &arguments);
        let model = Self {
            name: name.into(),
            module: parts.join("\n\n"),
            config: config(options),
            checks,
            results,
            unknown,
            untyped: types.untyped.borrow().clone(),
            externals: compiler.externals.clone(),
            arguments,
            positions: compiler.positions,
            cleanups: compiler.cleanups,
            shown,
            max_operations: options.max_operations,
            replay_errors: compiler.replay_errors,
            foreign_ids: compiler.foreign_ids.iter().map(|at| (at.file.to_string(), at.line)).collect(),
            assumptions: compiler.assumptions.iter().chain(&assumed).cloned().collect(),
            cancels,
            handles_cancellation: compiler.scopes || compiler.handles_cancellation,
            capped,
            fixed_inputs,
            chosen,
            versioned: compiler.versioned,
            minimum_versions: options.minimum_versions.is_some(),
            start_values,
            endless: endless(project, class)?,
            chooses: compiler.chooses,
            questions: compiler.questions,
            limits: compiler.limits,
            bounded_loops: compiler.bounded_loops,
            definitions: Definitions::default(),
            never_waits: options.signals.is_empty() && options.updates.is_empty(),
            max_messages: options.max_messages,
            is_unproven,
            memory: options.memory.unwrap_or(MEMORY),
            parallel_checks: options.parallel_checks,
            seconds: options.seconds,
            without_sampling: options.without_sampling,
            cache: options.cache.clone(),
            deadline: Mutex::new(None),
            late: late(),
        };

        Ok((model, compiler.sites, compiler.callers))
    }

    pub fn check(&self, directory: &Path) -> Result<Vec<Outcome>> {
        self.check_until(directory, self.deadline())
    }

    fn deadline(&self) -> Option<Duration> {
        self.seconds.map(|seconds| spent() + Duration::from_secs(seconds))
    }

    pub(crate) fn start_deadline(&self) {
        self.set_deadline(if self.late { Some(spent()) } else { self.deadline() });
    }

    fn set_deadline(&self, deadline: Option<Duration>) {
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) = deadline;
    }

    fn check_until(&self, directory: &Path, deadline: Option<Duration>) -> Result<Vec<Outcome>> {
        self.set_deadline(deadline);
        if self.late {
            let message = self.limit_message(&json!({ "status": TIME_LIMIT }), None);
            return Ok(self.checks.iter().map(|check| undetermined(check, message.clone())).collect());
        }
        self.save(directory)?;
        let mut answers = self.holding(directory, self.checks.iter().filter(|check| check.holds && !check.temporal).collect());
        let finite = answers.values().any(|report| report["status"] == "ok");
        if !self.chooses && !answers.values().any(|report| is_limit(report)) {
            answers.extend(self.started(
                directory,
                finite,
                self.checks.iter().filter_map(|check| check.started.as_deref().map(|name| (check, name))).collect(),
            ));
        }

        self.outcomes(directory, answers)
    }

    fn started<'a>(&self, directory: &Path, finite: bool, checks: Vec<(&'a Check, &'a str)>) -> HashMap<&'a str, Rc<Value>> {
        let mut answers = HashMap::new();
        let mut names: IndexSet<&str> = checks.iter().map(|(_, name)| *name).collect();
        let mut threshold = if finite { names.len().div_ceil(2) } else { 1 };
        let module = format!("{}_Cover", self.name);
        while names.len() > 1 {
            let set = tla::set(names.iter().map(|name| tla::string(name)));
            let cover = format!(
                "---- MODULE {module} ----\nEXTENDS {}\n{COVER} == Cardinality({{name \\in {set} : \\E id \\in DOMAIN state.operations : state.operations[id].name = name}}) < {threshold}\n====\n",
                self.name
            );
            let Some(report) = std::fs::write(directory.join(format!("{module}.tla")), cover)
                .and_then(|_| self.everystate(directory, COVER, &format!("INVARIANT {COVER}\n{VIEW}"), &module, &[]))
                .ok()
                .and_then(|output| self.report(&output, false))
            else {
                break;
            };
            let found: Vec<&str> = match report["status"].as_str() {
                Some("ok") if threshold == 1 => names.iter().copied().collect(),
                Some("ok") => {
                    threshold = threshold.div_ceil(2);
                    continue;
                }
                _ if is_limit(&report) => {
                    let report = Rc::new(json!({ "status": report["status"] }));
                    answers.extend(checks.iter().filter(|(_, name)| names.contains(name)).map(|(check, _)| (check.definition.as_str(), Rc::clone(&report))));
                    break;
                }
                Some("invariant") if report["name"] == COVER => {
                    let operations = last_operations(&report);
                    names.iter().copied().filter(|name| operations.iter().any(|operation| operation == name)).collect()
                }
                _ => break,
            };
            if found.is_empty() {
                break;
            }
            let report = Rc::new(json!({ "status": report["status"] }));
            answers.extend(checks.iter().filter(|(_, name)| found.contains(name)).map(|(check, _)| (check.definition.as_str(), Rc::clone(&report))));
            names.retain(|name| !found.contains(name));
            threshold = threshold.min(names.len().div_ceil(2));
        }

        answers
    }

    fn holding<'a>(&self, directory: &Path, mut checks: Vec<&'a Check>) -> HashMap<&'a str, Rc<Value>> {
        let mut answers = HashMap::new();
        while checks.len() > 1 {
            let lines: String = checks.iter().map(|check| format!("INVARIANT {}\n", check.definition)).chain([VIEW.into()]).collect();
            let report = self.everystate(directory, HOLDING, &lines, &self.name, &[]).ok().and_then(|output| self.report(&output, true)).unwrap_or_default();
            if report["status"] == "ok" || report["status"] == TIME_LIMIT || report["status"] == NO_PROGRESS {
                let report = Rc::new(report);
                answers.extend(checks.into_iter().map(|check| (check.definition.as_str(), Rc::clone(&report))));
                return answers;
            }
            let violated = matches!(report["status"].as_str(), Some("invariant" | "invariant-init"));
            let Some(position) = checks.iter().position(|check| violated && report["name"] == check.definition.as_str()) else {
                break;
            };
            answers.insert(checks.remove(position).definition.as_str(), Rc::new(report));
        }

        answers
    }

    fn outcomes<'a>(&'a self, directory: &Path, mut answers: HashMap<&'a str, Rc<Value>>) -> Result<Vec<Outcome>> {
        let mut outcomes = vec![];
        let mut bounds = Bounds::default();
        let mut limit = answers.values().find(|report| is_limit(report)).cloned();
        for check in &self.checks {
            match self.outcome(directory, check, &mut answers, &mut limit, &mut bounds) {
                Err(Error::Check(message)) => {
                    outcomes.push(Outcome { verdict: Verdict::Error, assumptions: self.assumptions.clone(), ..undetermined(check, message) })
                }
                outcome => outcomes.push(outcome?),
            }
        }

        Ok(outcomes)
    }

    fn outcome<'a>(
        &'a self,
        directory: &Path,
        check: &Check,
        answers: &mut HashMap<&'a str, Rc<Value>>,
        limit: &mut Option<Rc<Value>>,
        bounds: &mut Bounds,
    ) -> Result<Outcome> {
        let report = match (answers.remove(check.definition.as_str()), limit.as_ref()) {
            (Some(report), _) => report,
            (None, Some(report)) => report.clone(),
            (None, None) => Rc::new(self.run(directory, check, &[], check.holds || self.chooses)?),
        };
        let report = match is_limit(&report) {
            true => {
                *limit = Some(report.clone());
                match if check.temporal || self.without_sampling || report["status"] == NO_PROGRESS { Err(None) } else { self.sample(directory, check)? } {
                    Ok(sampled) => Rc::new(sampled),
                    Err(sampled) => return Ok(Outcome { assumptions: self.assumptions.clone(), ..undetermined(check, self.limit_message(&report, sampled)) }),
                }
            }
            false => report,
        };
        let cut = &mut bounds.operations;
        let (report, is_possible) = match self.certain(directory, check, &report, answers, cut)? {
            Certainty::Same => (report, false),
            Certainty::Of(certain) => (certain, false),
            Certainty::Guessed => (report, true),
        };
        let passed = holds(&report, check)? == check.holds;
        let bounded = passed == check.holds && self.is_bounded();
        if bounded {
            self.runs_to_the_end(directory, cut)?;
        }
        let verdict = match &*cut {
            _ if is_possible => Verdict::Possible,
            Some(bound) if bounded && bound["status"] != "ok" => Verdict::Undetermined,
            _ if passed => Verdict::Holds,
            _ => check.verdict,
        };
        let trace = match report["trace"].as_array() {
            Some(trace) if (!passed && check.holds) || (passed && self.minimum_versions) || is_possible => trace.as_slice(),
            _ => &[],
        };
        let r#loop = report["loopTo"].as_i64().filter(|_| !trace.is_empty()).and_then(|start| match usize::try_from(start) {
            Ok(start) => start.checked_sub(1),
            Err(_) => trace.len().checked_sub(2),
        });
        let repeats = cut.as_ref().and_then(|cut| repeated_operations(cut, &self.positions)).filter(|_| self.endless);
        let looped = |message: String| looped(message, repeats.as_deref());
        let trace_steps = steps(trace, &self.positions, self.start_values.then_some(&self.arguments));
        let last = trace.last().map(|entry| parse_value(entry["state"]["state"].as_str().unwrap_or_default()));
        let rejected =
            last.as_ref().and_then(|state| self.cleanups.get(state["rejected"].as_str()?)).filter(|_| matches!(check.failure, rules::Failure::Rejected(_)));
        let failure = &rejected.map(|place| rules::Failure::Rejected(Some(place.clone())));
        let failure = failure.as_ref().unwrap_or(&check.failure);
        let message = match &*cut {
            _ if is_possible => Some(rules::possible(failure, check.holds, &check.name, &choices(&trace_steps))),
            Some(bound) if verdict == Verdict::Undetermined && is_limit(bound) => Some(self.limit_message(bound, None)),
            Some(bound) if verdict == Verdict::Undetermined && !cut_loops(bound, "state").is_empty() => {
                let found = if passed { format!("The check {} found no violation.", check.name) } else { check.failure.message(&check.rule, None) };
                Some(format!("{found} {}", rules::stopped(&cut_loops(bound, "state"))))
            }
            Some(cut) if verdict == Verdict::Undetermined && passed => {
                let start = stopped_start(cut, &self.arguments).unwrap_or_default();
                self.max_operations.map(|bound| looped(rules::unviolated(&check.name, bound, &start)))
            }
            _ if verdict == Verdict::Undetermined => Some(looped(check.failure.message(&check.rule, self.max_operations))),
            _ => (!passed).then(|| failure.message(&check.rule, None)),
        };
        let (verdict, message) = match self.undecided(directory, check, verdict, bounds)? {
            None => (verdict, message),
            reason => (Verdict::Undetermined, reason),
        };
        let explained = check.test.as_ref().filter(|_| !passed);
        let values = match (explained, &last) {
            (Some(test), Some(state)) => run::values(test, &host_state(state, &self.shown, &self.positions), Some(&state["received"])),
            _ => vec![],
        };
        Ok(Outcome {
            rule: check.rule.clone(),
            check: check.name.clone(),
            passed: verdict == Verdict::Holds,
            verdict,
            message,
            values,
            unreached: explained.and_then(Test::unreached),
            trace: trace_steps,
            r#loop,
            engine: Engine::Model,
            assumptions: self.assumptions.clone(),
        })
    }

    fn certain<'a>(
        &'a self,
        directory: &Path,
        check: &Check,
        report: &Value,
        answers: &mut HashMap<&'a str, Rc<Value>>,
        cut: &mut Option<Value>,
    ) -> Result<Certainty> {
        let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str());
        let (Some(formula), Some(last)) = (&check.without_a_guess, last) else { return Ok(Certainty::Same) };
        if holds(report, check)? || parse_value(last)["guessed"] != true {
            return Ok(Certainty::Same);
        }
        if check.name == CAN_FINISH && self.always_finishes(directory, answers)? && self.runs_to_the_end(directory, cut)? {
            return Ok(Certainty::Same);
        }
        let module = format!("{}_Certain", self.name);
        std::fs::write(directory.join(format!("{module}.tla")), format!("---- MODULE {module} ----\nEXTENDS {}\n{CERTAIN} == {formula}\n====\n", self.name))?;
        let lines = if check.temporal { format!("PROPERTY {CERTAIN}\n") } else { format!("INVARIANT {CERTAIN}\n{VIEW}") };
        let output = self.everystate(directory, CERTAIN, &lines, &module, &[])?;

        Ok(match self.report(&output, true) {
            Some(certain) if !is_limit(&certain) && holds(&certain, check).is_ok_and(|holds| !holds) => Certainty::Of(Rc::new(certain)),
            _ => Certainty::Guessed,
        })
    }

    fn undecided(&self, directory: &Path, check: &Check, verdict: Verdict, bounds: &mut Bounds) -> Result<Option<String>> {
        let is_open_end = match verdict {
            Verdict::Holds => check.test == Some(Test::Finishes),
            Verdict::Violated => matches!(check.failure, rules::Failure::CanFinish),
            _ => false,
        };
        if is_open_end && !self.never_waits {
            let report = match bounds.messages.take() {
                Some(report) => report,
                None => self.invariant(directory, &self.name, BEFORE_THE_LAST_MESSAGE, BEFORE_THE_LAST_MESSAGE)?,
            };
            let report = bounds.messages.insert(report);
            return Ok(self.stopped_by(report, |_| rules::unfinished(&check.failure, self.max_messages)));
        }
        if verdict == Verdict::Holds && check.name == rules::NO_PHP_ERROR && self.is_unproven {
            let report = self.invariant(directory, &self.name, NO_ERROR_IS_ASSUMED, NO_ERROR_IS_ASSUMED)?;
            return Ok(self.stopped_by(&report, |state| rules::unproven(state["assumed"].as_str().unwrap_or_default())));
        }

        Ok(None)
    }

    fn stopped_by(&self, report: &Value, reason: impl Fn(&Value) -> String) -> Option<String> {
        if is_limit(report) {
            return Some(self.limit_message(report, None));
        }
        let last = report["trace"].as_array()?.last()?["state"]["state"].as_str()?;

        Some(reason(&parse_value(last)))
    }

    fn is_bounded(&self) -> bool {
        self.max_operations.is_some() || !self.bounded_loops.is_empty()
    }

    fn runs_to_the_end(&self, directory: &Path, cut: &mut Option<Value>) -> Result<bool> {
        if self.is_bounded() && cut.is_none() {
            *cut = Some(self.invariant(directory, &self.name, BEFORE_THE_BOUND, BEFORE_THE_BOUND)?);
        }

        Ok(cut.as_ref().is_none_or(|bound| bound["status"] == "ok"))
    }

    fn always_finishes<'a>(&'a self, directory: &Path, answers: &mut HashMap<&'a str, Rc<Value>>) -> Result<bool> {
        let Some(finishes) = self.checks.iter().find(|check| check.name == FINISHES && self.never_waits) else {
            return Ok(false);
        };
        let Ok(report) = self.run(directory, finishes, &[], true).map(Rc::new) else { return Ok(false) };
        answers.insert(&finishes.definition, report.clone());

        Ok(!is_limit(&report) && holds(&report, finishes)?)
    }

    pub(crate) fn limit_message(&self, report: &Value, sampled: Option<(u64, usize)>) -> String {
        if report["status"] == NO_PROGRESS {
            return format!("{STOPPED}{NO_PROGRESS_LIMIT}");
        }
        if report["status"] == NO_CHECKER {
            return format!(
                "{STOPPED}memory limit of {} MB before the model checker started. Give a memory limit of at least {} MB.",
                self.memory,
                self.smallest_memory()
            );
        }
        let stop = match report["status"] == TIME_LIMIT {
            true => format!("time limit of {} seconds", self.seconds.unwrap_or_default()),
            false => format!("memory limit of {} MB", self.memory),
        };
        let sampled = sampled.map_or_else(String::new, |(runs, depth)| format!(" {runs} sampled runs to the depth {depth} found no violation."));

        limit_text(&stop, &sampled)
    }

    fn sample(&self, directory: &Path, check: &Check) -> Result<std::result::Result<Value, Option<(u64, usize)>>> {
        let mut sampled = None;
        let mut runs = 0;
        for depth in SAMPLE_DEPTHS {
            let arguments = ["-simulate".into(), format!("num={SAMPLED_RUNS}"), "-depth".into(), depth.to_string(), "-seed".into(), SEED.into()];
            let report = self.run(directory, check, &arguments, false)?;
            if is_limit(&report) {
                break;
            }
            if !holds(&report, check)? {
                match self.confirmed(directory, check)? {
                    Some(true) => return Ok(Ok(read_json(&directory.join(SAMPLED_REPORT)).map_err(|error| stopped(check, error))?)),
                    Some(false) => {}
                    None => break,
                }
            }
            runs += report["traces"].as_u64().unwrap_or_default();
            sampled = Some((runs, depth));
        }

        Ok(Err(sampled))
    }

    fn confirmed(&self, directory: &Path, check: &Check) -> Result<Option<bool>> {
        let sampled: Sampled = read_json(&directory.join(SAMPLED_REPORT)).map_err(|error| stopped(check, error))?;
        let observations: Vec<_> = sampled
            .trace
            .into_iter()
            .map(|step| {
                let batch = observed(parse_value(&step.state.batch));
                match step.action {
                    Some(action) => json!({"action": action, "state": {"batch": batch}}),
                    None => json!({"state": {"batch": batch}}),
                }
                .to_string()
            })
            .collect();
        std::fs::write(directory.join(SAMPLED_TRACE), observations.join("\n") + "\n")?;
        let arguments = ["conform", "-json", "-trace", SAMPLED_TRACE, "-config", &format!("{}.cfg", check.definition), &format!("{}.tla", self.name)];
        let output = self.start_checker(directory, &arguments.map(String::from))?;

        Ok(output.ok().map(|output| output.status.code() == Some(CONFORM_VIOLATES_AN_INVARIANT)))
    }

    fn run(&self, directory: &Path, check: &Check, arguments: &[String], whole_trace: bool) -> Result<Value> {
        let definition = &check.definition;
        let lines = match check.temporal {
            true => format!("PROPERTY {definition}\n"),
            false => format!("INVARIANT {definition}\n{VIEW}"),
        };
        let output = self.everystate(directory, definition, &lines, &self.name, arguments)?;
        let report = self.report(&output, whole_trace);
        if !arguments.is_empty()
            && report.as_ref().is_some_and(|report| !is_limit(report))
            && let Ok(output) = &output
        {
            std::fs::rename(&output.stdout, directory.join(SAMPLED_REPORT))?;
        }

        report.ok_or_else(|| stopped(check, output.map(|output| output.text()).unwrap_or_default()))
    }

    pub(crate) fn invariant(&self, directory: &Path, module: &str, config: &str, definition: &str) -> Result<Value> {
        let lines = format!("INVARIANT {definition}\n{VIEW}");
        let output = self.everystate(directory, config, &lines, module, &[])?;
        if let Some(report) = self.report(&output, definition != BEFORE_THE_BOUND)
            && (is_limit(&report) || report["status"] == "ok" || (report["status"] == "invariant" && report["name"] == definition))
        {
            return Ok(report);
        }
        Err(Error::Project(output.map(|output| output.text()).unwrap_or_default()))
    }

    fn everystate(
        &self,
        directory: &Path,
        name: &str,
        lines: &str,
        module: &str,
        arguments: &[String],
    ) -> io::Result<std::result::Result<Finished, &'static str>> {
        let config = format!("{name}.cfg");
        let text = format!("{HEADER}{lines}");
        std::fs::write(directory.join(&config), &text)?;
        let Some(memory) = self.checker_memory() else {
            return Ok(Err(NO_CHECKER));
        };
        let Some(cache) = &self.cache else {
            return self.checker(directory, &config, module, arguments, memory);
        };
        let key_of = |config: &[u8]| cache::key(directory, module, &[config, arguments.join("\0").as_bytes()]);
        let key = match key_of(text.as_bytes()) {
            Err(error) if error.kind() == io::ErrorKind::TimedOut => return Ok(Err(NO_PROGRESS)),
            key => key?,
        };
        if let Some((output, time)) = cache::read(cache, &key) {
            charge(time);
            let stdout = directory.join(CHECKER_OUTPUT);
            std::fs::write(&stdout, &output.stdout)?;
            return Ok(Ok(Finished { status: output.status, stdout, stderr: output.stderr }));
        }
        let budget = self.budget();
        if budget == Some(Duration::ZERO) {
            return Ok(Err(TIME_LIMIT));
        }
        if let Some(stop) = cache::read_stop(cache, &key).filter(|stop| stop.memory == memory)
            && let Some(status) = [MEMORY_LIMIT, TIME_LIMIT].into_iter().find(|status| *status == stop.status)
            && (status == MEMORY_LIMIT || budget.is_some_and(|budget| budget <= stop.time.mul_f64(SAME_TIME_LIMIT)))
        {
            charge(stop.time);
            return Ok(Err(status));
        }
        let started = spent();
        let output = self.checker(directory, &config, module, arguments, memory)?;
        let time = spent() - started;
        if cache.parent().is_some_and(|output| cache::holds(&output.join(cache::LOCK)))
            && std::fs::read(directory.join(&config)).is_ok_and(|config| key_of(&config).is_ok_and(|again| again == key))
        {
            match &output {
                Ok(output) => {
                    cache::store(cache, &key, &Output { status: output.status, stdout: std::fs::read(&output.stdout)?, stderr: output.stderr.clone() }, time);
                }
                Err(NO_PROGRESS) => {}
                Err(status) => cache::store_stop(cache, &key, &Stop { status: status.to_string(), time, memory }),
            }
        }

        Ok(output)
    }

    fn checker(
        &self,
        directory: &Path,
        config: &str,
        module: &str,
        arguments: &[String],
        memory: u64,
    ) -> io::Result<std::result::Result<Finished, &'static str>> {
        let options = ["-json", "-workers", WORKERS, "-config", config, &format!("-Xmx{memory}m")].map(String::from);
        let output = self.start_checker(directory, &[&options[..], arguments, &[format!("{module}.tla")]].concat())?;

        Ok(if output.as_ref().is_ok_and(out_of_memory) { Err(MEMORY_LIMIT) } else { output })
    }

    fn budget(&self) -> Option<Duration> {
        let deadline = *self.deadline.lock().unwrap_or_else(PoisonError::into_inner);

        deadline.map(|deadline| deadline.saturating_sub(spent()))
    }

    pub(crate) fn start_checker(&self, directory: &Path, arguments: &[String]) -> io::Result<std::result::Result<Finished, &'static str>> {
        let budget = self.budget();
        if budget == Some(Duration::ZERO) {
            return Ok(Err(TIME_LIMIT));
        }
        let started = Instant::now();
        let stdout = directory.join(CHECKER_OUTPUT);
        let mut child =
            children::spawn(Command::new("everystate").args(arguments).current_dir(directory).stdout(std::fs::File::create(&stdout)?).stderr(Stdio::piped()))?;
        let stderr = drain(child.stderr.take().expect("piped stderr"));
        let share = self.share();
        let status = loop {
            if let Some((status, used)) = children::reap(&child)? {
                charge(used);
                break status;
            }
            if let Some(used) = cpu_time(child.id()) {
                let stop = match budget.is_some_and(|budget| used >= budget) {
                    true => Some(TIME_LIMIT),
                    false if children::memory(child.id()) / MEGABYTE > share => Some(MEMORY_LIMIT),
                    false => children::makes_no_progress(started, used).then_some(NO_PROGRESS),
                };
                if let Some(stop) = stop {
                    charge(used);
                    children::kill(&mut child);
                    return Ok(Err(stop));
                }
            }
            thread::sleep(POLL);
        };

        Ok(Ok(Finished { status, stdout, stderr: stderr.join().expect("stderr reader")? }))
    }

    fn smallest_memory(&self) -> u64 {
        (TOOL_MEMORY + u64::from(self.parallel_checks.max(1)) * (CHECKER_RESERVE + CHECKER_MINIMUM)).next_power_of_two()
    }

    fn share(&self) -> u64 {
        u64::from(self.memory).saturating_sub(TOOL_MEMORY) / u64::from(self.parallel_checks.max(1))
    }

    fn checker_memory(&self) -> Option<u64> {
        Some(self.share().saturating_sub(CHECKER_RESERVE)).filter(|memory| *memory >= CHECKER_MINIMUM)
    }

    fn report(&self, output: &std::result::Result<Finished, &str>, whole_trace: bool) -> Option<Value> {
        let output = match output {
            Ok(output) => output,
            Err(status) => return Some(json!({ "status": status })),
        };
        if output.status.code() == Some(OUT_OF_MEMORY_EXIT)
            && let Ok(mut report) = read_json::<Value>(&output.stdout)
            && report["status"] == "error"
        {
            report["message"] = json!(format!("{}{CHECKER_ERROR}", report["message"].as_str().unwrap_or_default()));
            return Some(report);
        }

        match whole_trace {
            true => read_json(&output.stdout).ok(),
            false => read_json::<WithTheLastState>(&output.stdout).ok().map(|report| Value::Object(report.0)),
        }
    }

    pub(crate) fn check_replay(&self) -> Result<()> {
        self.replay_errors.first().map_or(Ok(()), |error| Err(error.clone()))
    }

    pub fn save(&self, directory: &Path) -> io::Result<PathBuf> {
        std::fs::create_dir_all(directory)?;
        std::fs::write(directory.join("PhpValues.tla"), VALUES)?;
        std::fs::write(directory.join("WorkflowRuntime.tla"), RUNTIME)?;
        std::fs::write(directory.join(format!("{}.cfg", self.name)), &self.config)?;
        let path = directory.join(format!("{}.tla", self.name));
        std::fs::write(&path, &self.module)?;

        Ok(path)
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn resident() -> u64 {
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_taskinfo>()).unwrap_or(libc::c_int::MAX);
    match unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size) } == size {
        true => info.pti_resident_size,
        false => 0,
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn resident() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|text| text.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or_default();
    pages * u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or_default()
}

pub(crate) struct Finished {
    pub(crate) status: ExitStatus,
    pub(crate) stdout: PathBuf,
    pub(crate) stderr: Vec<u8>,
}

impl Finished {
    pub(crate) fn text(&self) -> String {
        let stdout = std::fs::read(&self.stdout).unwrap_or_default();

        String::from_utf8_lossy(&[stdout.as_slice(), &self.stderr].concat()).trim().to_string()
    }
}

fn out_of_memory(output: &Finished) -> bool {
    let message = || read_json::<Value>(&output.stdout).ok().and_then(|report| report["message"].as_str().map(String::from));

    output.status.code() == Some(OUT_OF_MEMORY_EXIT) && message().is_some_and(|message| message.contains(OUT_OF_MEMORY_ERROR))
}

#[derive(Deserialize)]
struct Sampled {
    trace: Vec<SampledStep>,
}

#[derive(Deserialize)]
struct SampledStep {
    action: Option<String>,
    state: SampledState,
}

#[derive(Deserialize)]
struct SampledState {
    batch: String,
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> std::result::Result<T, serde_json::Error> {
    let file = std::fs::File::open(path).map_err(serde_json::Error::io)?;

    serde_json::from_reader(io::BufReader::new(file))
}

struct WithTheLastState(serde_json::Map<String, Value>);

impl<'de> Deserialize<'de> for WithTheLastState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_map(WithTheLastState(serde_json::Map::new()))
    }
}

impl<'de> Visitor<'de> for WithTheLastState {
    type Value = Self;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a report of the model checker")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut fields: A) -> std::result::Result<Self, A::Error> {
        while let Some(name) = fields.next_key::<String>()? {
            let value = match name.as_str() {
                "trace" => Value::Array(fields.next_value::<StartAndLastState>()?.0),
                _ => fields.next_value()?,
            };
            self.0.insert(name, value);
        }

        Ok(self)
    }
}

#[derive(Default)]
struct StartAndLastState(Vec<Value>);

impl<'de> Deserialize<'de> for StartAndLastState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_seq(StartAndLastState::default())
    }
}

impl<'de> Visitor<'de> for StartAndLastState {
    type Value = Self;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a trace")
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut states: A) -> std::result::Result<Self, A::Error> {
        let initial = states.next_element()?;
        while let Some(state) = states.next_element()? {
            self.0.truncate(1);
            self.0.push(state);
        }
        if self.0.is_empty() {
            self.0.extend(initial);
        }

        Ok(self)
    }
}

pub(crate) fn units(memory: u32, jobs: usize) -> usize {
    let free = u64::from(memory).saturating_sub(TOOL_MEMORY);
    let fitting = usize::try_from(free / THREAD_MEMORY).unwrap_or(usize::MAX);

    MAX_THREADS.min(jobs).min(fitting).max(1)
}

pub(crate) fn cores() -> usize {
    thread::available_parallelism().map_or(1, |count| count.get())
}

pub(crate) fn looped(message: String, operations: Option<&str>) -> String {
    match (message.strip_suffix(rules::BOUND_ADVICE), operations) {
        (Some(start), Some(operations)) => format!(
            "{start} The run repeats {operations} and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable."
        ),
        _ => message,
    }
}

pub(crate) fn limit_text(stop: &str, sampled: &str) -> String {
    format!("{STOPPED}{stop}.{sampled} Give the option maxOperations or a smaller world.")
}

pub(crate) fn is_limit(report: &Value) -> bool {
    [MEMORY_LIMIT, TIME_LIMIT, NO_CHECKER, NO_PROGRESS].iter().any(|status| report["status"] == *status)
}

fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut bytes = vec![];
        pipe.read_to_end(&mut bytes).map(|_| bytes)
    })
}

fn undetermined(check: &Check, message: String) -> Outcome {
    Outcome {
        rule: check.rule.clone(),
        check: check.name.clone(),
        passed: false,
        verdict: Verdict::Undetermined,
        message: Some(message),
        values: vec![],
        unreached: None,
        trace: vec![],
        r#loop: None,
        engine: Engine::Model,
        assumptions: vec![],
    }
}

fn observed(value: Value) -> Value {
    match value {
        Value::Null => NULL.into(),
        Value::Array(items) => items.into_iter().map(observed).collect(),
        Value::Object(mut fields) if fields.len() == 1 && fields.contains_key("constant") => fields.remove("constant").unwrap_or_default(),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(name, field)| (name, observed(field))).collect()),
        other => other,
    }
}

fn last_operations(report: &Value) -> Vec<String> {
    let state = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"]["state"].as_str()).map_or(Value::Null, parse_value);
    let operations: Vec<&Value> = match &state["operations"] {
        Value::Array(items) => items.iter().collect(),
        Value::Object(fields) => fields.values().collect(),
        _ => vec![],
    };

    operations.into_iter().filter_map(|operation| operation["name"].as_str().map(String::from)).collect()
}

fn holds(report: &Value, check: &Check) -> Result<bool> {
    let status = report["status"].as_str().unwrap_or_default();
    match status {
        "ok" => Ok(true),
        "invariant" | "invariant-init" | "action-property" | "liveness" | "implied-init" => Ok(false),
        _ => Err(stopped(check, report["message"].as_str().map_or_else(|| format!("the model checker gives the status {status}"), String::from))),
    }
}

fn stopped(check: &Check, reason: impl std::fmt::Display) -> Error {
    let reason = reason.to_string();
    let inner = |text: &str| {
        let quoted = tla::string(text);
        quoted[1..quoted.len() - 1].to_string()
    };
    let (prefix, suffix) = (inner(&rules::unknown_value(&check.rule)), inner(rules::UNKNOWN_VALUE_ACTION));
    if let Some(start) = reason.find(&prefix)
        && let Some(length) = reason[start..].find(&suffix)
        && let Ok(message) = serde_json::from_str::<String>(&format!("\"{}\"", &reason[start..start + length + suffix.len()]))
    {
        return Error::Check(message);
    }
    Error::Check(format!("The check {} of the rule {} stops with an error: {}", check.name, check.rule, model_message(&reason.to_string())))
}

pub(crate) fn model_message(reason: &str) -> String {
    reason.strip_prefix(ASSERTION).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_else(|| reason.into())
}

fn config(options: &ModelOptions) -> String {
    let mut lines = vec![HEADER.to_string()];
    lines.extend(options.invariants.keys().map(|name| format!("INVARIANT {name}\n")));
    lines.extend(options.properties.keys().map(|name| format!("PROPERTY {name}\n")));

    lines.concat()
}

pub(crate) fn has_start_values(options: &ModelOptions, arguments: &Arguments) -> bool {
    options.arguments_omitted == matches!(arguments, Arguments::Named(_))
}

pub(crate) fn write_start_values(events: &mut Value, arguments: &Arguments) {
    for event in events.as_array_mut().into_iter().flatten().filter(|event| event["event"] == "start") {
        if let Some((_, values)) = arguments.tuples().into_iter().find(|(tuple, _)| *tuple == event["arguments"].as_str()) {
            event["arguments"] = json!(values);
        }
    }
}

fn steps(trace: &[Value], positions: &Positions, start_values: Option<&Arguments>) -> Vec<Step> {
    let step = |entry: &Value| {
        let mut state = parse_value(entry["state"]["state"].as_str().unwrap_or_default());
        let commands = state["commands"].as_array().map_or(vec![], |frames| {
            frames.iter().flat_map(|frame| frame.as_array().cloned().unwrap_or_default()).map(|command| located(php_values(command), positions)).collect()
        });
        let mut events = parse_value(entry["state"]["batch"].as_str().unwrap_or_default());
        if let Some(arguments) = start_values {
            write_start_values(&mut events, arguments);
        }
        for event in events.as_array_mut().into_iter().flatten().filter(|event| event["event"] == "reply") {
            for field in ["value", "error"] {
                if let Some(reply) = event.get_mut(field) {
                    *reply = unwrapped(reply.take());
                }
            }
        }
        let events = events.as_array().map_or(Value::Null, |events| events.iter().cloned().map(php_values).collect());
        Step { status: state["status"].take(), events: sorted(events), commands: sorted(Value::Array(commands)) }
    };

    trace.iter().filter(|entry| !entry["action"].is_null()).map(step).collect()
}

pub(crate) fn choices(steps: &[Step]) -> Vec<&Value> {
    steps.iter().flat_map(|step| step.events.as_array().into_iter().flatten()).filter(|event| event["event"] == "choice").collect()
}

fn php_values(mut item: Value) -> Value {
    let each = |list: &mut Value| list.as_array_mut().into_iter().flatten().for_each(|value| *value = plain(value));
    for (name, field) in item.as_object_mut().into_iter().flatten() {
        match name.as_str() {
            "result" | "value" => *field = plain(field),
            "args" => each(field),
            "message" => field.as_object_mut().into_iter().flatten().for_each(|(_, list)| each(list)),
            _ => {}
        }
    }

    item
}

pub(crate) fn located(mut command: Value, positions: &Positions) -> Value {
    if let Some(sent) = senders(&command, positions) {
        command["at"] = json!(sent);
    }

    command
}

pub(crate) fn senders<'a>(command: &Value, positions: &'a Positions) -> Option<&'a Vec<String>> {
    let kind = command["command"].as_str().unwrap_or_default();
    let name = match kind {
        "CompleteWorkflow" => command["failure"]["class"].as_str(),
        _ => command["name"].as_str(),
    };

    positions.get(&position_key(kind, name.unwrap_or_default()))
}

fn host_state(state: &Value, shown: &[String], positions: &Positions) -> State {
    let plain_items = |items: &Value| Value::Array(items.as_array().into_iter().flatten().map(plain).collect());
    let numbered_operations = numbered(&state["operations"]);
    let operations = numbered_operations
        .iter()
        .map(|&(id, operation)| {
            let number = |field: &str| operation[field].as_u64().unwrap_or_default();
            let text = |field: &str| operation[field].as_str().unwrap_or_default().to_string();
            let operation = Operation {
                kind: text("kind"),
                name: text("name"),
                args: plain_items(&operation["args"]),
                wait: operation["wait"] == true,
                abandoned: operation["abandoned"] == true,
                cancellation: text("cancellation"),
                status: text("status"),
                cancelled: operation["cancelled"] == true,
                executed: number("executed") as usize,
                attempts: number("attempts"),
                target: operation["child"]
                    .as_u64()
                    .and_then(|child| numbered_operations.iter().find(|(other, _)| *other == child))
                    .map_or(Value::Null, |(_, child)| json!({ "child": child["name"] })),
                ..Operation::default()
            };
            (id, operation)
        })
        .collect();
    let updates = state["updates"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, update)| {
            let (name, args) = update["message"].as_object()?.iter().next()?;
            let status = update["status"].as_str().unwrap_or_default().to_string();
            Some((id.clone(), Update { name: name.clone(), args: plain_items(args), status, result: plain(&update["result"]) }))
        })
        .collect();
    let heap = &state["heap"][0];
    let workflow = shown.iter().filter_map(|field| heap.get(tla::identifier(field)).map(|value| (field.clone(), plain(value)))).collect();
    let promises = state["promises"].as_array().map_or(&[][..], Vec::as_slice);
    let pending = |scope: &Value| {
        let promise = scope["promise"].as_u64().and_then(|index| promises.get((index as usize).checked_sub(1)?));
        matches!(scope["kind"].as_str(), Some("signal" | "update")) && promise.is_some_and(|promise| promise["status"] == "pending")
    };

    State {
        status: state["status"].as_str().unwrap_or_default().to_string(),
        operations,
        result: if state["status"] == "continued" { plain_items(&state["result"]) } else { plain(&state["result"]) },
        workflow: Value::Object(workflow),
        handlers: !state["scopes"].as_array().into_iter().flatten().any(pending),
        php_error: php_error(&state["phpError"], positions),
        messages: 0,
        cancel_requested: false,
        lost: 0,
        received: vec![],
        updates,
        queries: state["queries"].as_object().into_iter().flatten().filter_map(|(label, found)| Some((label.clone(), plain(found.get(0)?)))).collect(),
        due: vec![],
    }
}

fn php_error(error: &Value, positions: &Positions) -> Value {
    let Some(class) = error["class"].as_str() else {
        return Value::Null;
    };
    let text = format!("{class}: {}", observed(error["message"].clone()).as_str().unwrap_or_default());

    Value::String(match positions.get(&position_key(PHP_ERROR, &text)).or_else(|| positions.get(&position_key(PHP_ERROR, class))) {
        Some(sites) => format!("{text} at {}", sites.join(" or ")),
        None => text,
    })
}

fn numbered(items: &Value) -> Vec<(u64, &Value)> {
    match items {
        Value::Array(items) => (1..).zip(items).collect(),
        Value::Object(items) => items.iter().filter_map(|(id, item)| Some((id.parse().ok()?, item))).collect(),
        _ => vec![],
    }
}

pub(crate) fn endless(project: &Project, class: &str) -> Result<bool> {
    let workflow = project.workflow(class)?;
    let handlers = std::iter::once(&workflow.handler).chain(workflow.signals.iter().chain(&workflow.updates).map(|(_, handler)| handler));
    for handler in handlers {
        if project.method(class, handler)?.is_some_and(|method| has_endless_loop(&method.body)) {
            return Ok(true);
        }
    }

    Ok(project.registrations(class)?.iter().filter_map(|registration| registration.handler.as_ref()).any(|handler| has_endless_loop(&handler.body)))
}

fn has_endless_loop(statements: &[Line]) -> bool {
    let always = |condition: Option<&Expr>| condition.is_none_or(|condition| matches!(condition.node, Node::Bool(true)));
    statements.iter().any(|statement| match &statement.kind {
        Statement::For { conditions, body, .. } if always(conditions.last()) => !exits(body),
        Statement::DoWhile { body, condition } if always(Some(condition)) => !exits(body),
        Statement::If { clauses, otherwise } => clauses.iter().any(|(_, body)| has_endless_loop(body)) || has_endless_loop(otherwise),
        Statement::For { body, .. } | Statement::DoWhile { body, .. } | Statement::Foreach { body, .. } | Statement::Block(body) => has_endless_loop(body),
        Statement::Try { body, catches, .. } => has_endless_loop(body) || catches.iter().any(|caught| has_endless_loop(&caught.body)),
        _ => false,
    })
}

fn exits(statements: &[Line]) -> bool {
    statements.iter().any(|statement| match &statement.kind {
        Statement::Break(_) | Statement::Return(_) => true,
        Statement::Expression(expression) => matches!(expression.node, Node::Throw(_)),
        Statement::If { clauses, otherwise } => clauses.iter().any(|(_, body)| exits(body)) || exits(otherwise),
        Statement::For { body, .. } | Statement::DoWhile { body, .. } | Statement::Foreach { body, .. } | Statement::Block(body) => exits(body),
        Statement::Try { body, catches, finally } => {
            exits(body) || catches.iter().any(|caught| exits(&caught.body)) || finally.as_ref().is_some_and(|finally| exits(finally))
        }
        Statement::Switch { cases, .. } => cases.iter().any(|case| exits(&case.body)),
        _ => false,
    })
}

pub(crate) fn cut_loops(report: &Value, variable: &str) -> Vec<String> {
    let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"][variable].as_str());

    last.map_or_else(Vec::new, |state| cut_of(&parse_value(state)))
}

pub(crate) fn cut_of(state: &Value) -> Vec<String> {
    state["cut"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn repeated_operations(cut: &Value, positions: &Positions) -> Option<String> {
    let state = parse_value(cut["trace"].as_array()?.last()?["state"]["state"].as_str()?);
    let operations: Vec<(&str, &str)> = state["operations"]
        .as_array()?
        .iter()
        .map(|operation| (operation["kind"].as_str().unwrap_or_default(), operation["name"].as_str().unwrap_or_default()))
        .collect();

    repeated(&operations, positions)
}

pub(crate) fn repeated(operations: &[(&str, &str)], positions: &Positions) -> Option<String> {
    let count = operations.len();
    let period = (1..=count / 2).find(|&length| operations[count - length..] == operations[count - 2 * length..count - length])?;

    Some(operations[count - period..].iter().map(|(kind, name)| with_place(kind, name, positions)).collect::<Vec<_>>().join(", "))
}

fn with_place(kind: &str, name: &str, positions: &Positions) -> String {
    let shown = if name.is_empty() { kind } else { name };
    let command = match kind {
        "activity" => "ExecuteActivity",
        "localActivity" => "ExecuteLocalActivity",
        "child" => "ExecuteChildWorkflow",
        "nexus" => "ExecuteNexusOperation",
        "childSignal" => "SignalExternalWorkflow",
        "timer" => "NewTimer",
        _ => return shown.into(),
    };
    let own: Vec<&String> = positions.get(&position_key(command, name)).into_iter().flatten().filter(|place| !place.starts_with("vendor/")).collect();
    match own[..] {
        [place] => format!("{shown} in {}", place.rsplit('/').next().unwrap_or_default()),
        _ => shown.into(),
    }
}

fn unwrapped(reply: Value) -> Value {
    match reply {
        Value::Array(mut items) if items.len() == 1 => items.remove(0),
        Value::Object(fields) if fields.len() == 1 => fields.into_values().next().unwrap_or_default(),
        other => other,
    }
}

pub(crate) fn name_in_use(name: &str, owner: &str) -> Error {
    Error::Project(format!("The rule name {name} is already in use, because {owner}. Give the rule another name."))
}

pub(crate) fn owner(name: &str) -> &'static str {
    if tla::KEYWORDS.split_whitespace().any(|keyword| keyword == name) {
        "it is a keyword of TLA+"
    } else if !STANDARD_NAMES.contains(&name) && defined_names(&[VALUES]).contains(name) {
        "the module PhpValues of the model defines it"
    } else {
        "the model defines it"
    }
}

pub(crate) fn rule_of<'a>(name: &'a str, rules: &IndexMap<String, Rule>) -> Option<&'a str> {
    ["Applies", "Reaches"].iter().find_map(|suffix| name.strip_suffix(suffix).filter(|base| rules.contains_key(*base)))
}

pub(crate) fn standard_in_use<'a>(
    rules: impl IntoIterator<Item = &'a String>,
    checks: impl Iterator<Item = (&'a String, &'a String)> + Clone,
) -> Option<Error> {
    rules.into_iter().find_map(|rule| {
        let check = checks.clone().find(|(name, definition)| *name == rule || *definition == rule)?;
        Some(name_in_use(rule, &format!("the standard check {} defines it", check.0)))
    })
}

fn defined_names(texts: &[&str]) -> HashSet<String> {
    let mut names: HashSet<String> = STANDARD_NAMES.into_iter().chain(tla::KEYWORDS.split_whitespace()).map(String::from).collect();
    for line in texts.iter().flat_map(|text| text.lines()) {
        let name = line.split(|symbol: char| !symbol.is_ascii_alphanumeric() && symbol != '_').next().unwrap_or_default();
        let rest = line[name.len()..].trim_start();
        if !name.is_empty() && (rest.starts_with("==") || rest.starts_with('(')) {
            names.insert(name.to_string());
        }
    }

    names
}

pub(crate) fn sorted(value: Value) -> Value {
    match value {
        Value::Array(items) => items.into_iter().map(sorted).collect(),
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.into_iter().collect();
            fields.sort_by(|(left, _), (right, _)| left.cmp(right));
            Value::Object(
                fields.into_iter().map(|(name, item)| (name.clone(), if PHP_VALUES.contains(&name.as_str()) { item } else { sorted(item) })).collect(),
            )
        }
        other => other,
    }
}

pub(crate) fn variants(messages: &Messages) -> impl Iterator<Item = (&String, &Vec<Value>)> {
    messages.iter().flat_map(|(name, variants)| variants.iter().map(move |arguments| (name, arguments)))
}

fn method<'a>(handlers: &'a [(String, String)], known: &[&str], name: &str, kind: &str) -> Result<Option<&'a str>> {
    if !known.contains(&name) {
        return Err(Error::missing(&format!("the option {kind}s"), kind, name, known.to_vec()));
    }

    Ok(handlers.iter().find(|(other, _)| other == name).map(|(_, method)| method.as_str()))
}

pub(crate) fn asked_queries(rules: &Value) -> Vec<String> {
    match rules {
        Value::Array(items) => items.iter().flat_map(asked_queries).collect(),
        Value::Object(fields) => {
            let named = fields.get("query").and_then(|query| query.as_str().or_else(|| query.get("name")?.as_str()));
            named.map(String::from).into_iter().chain(fields.values().flat_map(asked_queries)).collect()
        }
        _ => vec![],
    }
}

pub(crate) fn message(name: &str, arguments: &[Value]) -> String {
    format!("({} :> {})", tla::string(name), tla::sequence(arguments.iter().map(tla::literal)))
}

fn events(kind: &str, messages: &Messages) -> String {
    tla::set(variants(messages).map(|(name, arguments)| tla::record(&[("event", tla::string(kind)), ("message", message(name, arguments))])))
}

fn cases(cases: impl IntoIterator<Item = (String, String)>, other: Option<&str>) -> String {
    let mut lines: Vec<_> = cases.into_iter().map(|(condition, value)| format!("{condition} -> {value}")).collect();
    match other {
        Some(other) if lines.is_empty() => return other.into(),
        Some(other) => lines.push(format!("OTHER -> {other}")),
        None => {}
    }

    format!("CASE {}", lines.join("\n      [] "))
}

fn results(types: &Types, class: &str, compiler: &Compiler, options: &ModelOptions, world: Option<&Results>) -> Result<(Results, Vec<String>, Vec<String>)> {
    let (project, unvalued) = (types.project, types.unvalued.borrow());
    let mut named = options.results.keys().chain(options.failures.keys());
    let known = |name: &str| world.map_or_else(|| options.operation(&compiler.results, name).is_some(), |world| options.operation(world, name).is_some());
    let is_external = |name: &String| compiler.externals.contains(name) && !options.results.contains_key(name);
    if let Some(unknown) = named.find(|name| !known(name) && !is_external(name)) {
        let source = if options.results.contains_key(unknown) { "the option results" } else { "the option failures" };
        let names = match world {
            Some(world) => world.keys().map(String::as_str).collect(),
            None => compiler.results.keys().map(String::as_str).collect(),
        };
        return Err(Error::missing(source, "activity or child workflow", unknown, names));
    }

    let mut result = IndexMap::new();
    let mut unknown = vec![];
    let mut assumed = vec![];
    for (name, kinds) in &compiler.results {
        let values = match options.operation(&options.results, name) {
            Some(values) => values.clone(),
            None if kinds.iter().all(|kind| kind.kind == Kind::Opaque) => {
                if unvalued.contains(name)
                    && let Some((at, _)) = compiler.result_sites.iter().find(|(_, site)| site == name)
                {
                    assumed.push(format!(
                        "The tool has no value for the result of {name} in {}. It takes the result as a value that the model does not know.",
                        crate::compiler::place(at)
                    ));
                }
                unknown.push(name.clone());
                continue;
            }
            None if options.alternatives == Some(Alternatives::Types) => {
                let constants = compared_constants(project, class, &compiler.result_sites)?;
                let mut values = vec![];
                for kind in kinds {
                    for value in with_constants(result_alternatives(types, name, kind, options.breadth)?, kind, constants.get(&Input::Result(name.clone()))) {
                        if !values.contains(&value) {
                            values.push(value);
                        }
                    }
                }
                let value_kinds: HashSet<_> = values.iter().filter(|value| !value.is_null()).map(std::mem::discriminant).collect();
                if value_kinds.len() > 1 {
                    return Err(different_result_types(name));
                }
                values
            }
            None => {
                let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
                let defaults: IndexSet<Vec<Value>> = kinds
                    .iter()
                    .map(|kind| chosen_values(types, name, kind))
                    .collect::<Result<Option<_>>>()?
                    .ok_or_else(|| Error::Project(format!("Set the results of {name}. {}", Action::Give(&shape).text())))?;
                match defaults.into_iter().collect::<Vec<_>>().as_slice() {
                    [values] => values.clone(),
                    _ => return Err(different_result_types(name)),
                }
            }
        };
        if values.is_empty() && options.operation(&options.failures, name).is_none_or(Vec::is_empty) {
            let shape = format!("\"results\": {{\"{name}\": [<result>]}} or \"failures\": {{\"{name}\": [\"<message>\"]}}");
            return Err(Error::Project(format!("The operation {name} has no result and no failure. {}", Action::Give(&shape).text())));
        }
        result.insert(name.clone(), values);
    }

    Ok((result, unknown, assumed))
}

pub(crate) fn untyped_child(name: &str) -> String {
    format!(
        "Set the results of {name}. The workflow method of {name} has no #[ReturnType], so the SDK gives the result of the child workflow with no type. Give the option \"results\": {{\"{name}\": [<result>]}}, or add #[ReturnType] to that method."
    )
}

fn different_result_types(name: &str) -> Error {
    let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
    Error::Project(format!("The calls of {name} ask different result types. Set the results of {name}. {}", Action::Give(&shape).text()))
}

pub(crate) fn has_value(project: &Project, name: &str, kind: &Type, options: &ModelOptions) -> Result<bool> {
    let is_widened = options.alternatives == Some(Alternatives::Types) && kind.is(&[Kind::Array, Kind::Enum]);

    Ok(is_widened || default_values(project, name, kind)?.is_some())
}

fn default_values(project: &Project, name: &str, kind: &Type) -> Result<Option<Vec<Value>>> {
    Ok(match (kind.kind, kind.class.as_deref()) {
        (Kind::Bool, Some("true")) => Some(vec![true.into()]),
        (Kind::Bool, Some("false")) => Some(vec![false.into()]),
        (Kind::Bool, _) => Some(vec![true.into(), false.into()]),
        (Kind::Object, Some(class)) => object_default(project, class, false)?.map(|value| vec![value]),
        (kind, _) => default_value(name, kind).map(|value| vec![value]),
    })
}

fn chosen_values(types: &Types, name: &str, kind: &Type) -> Result<Option<Vec<Value>>> {
    let values = match kind.class.as_deref().filter(|_| kind.kind == Kind::Object) {
        Some(class) => Some(object_alternatives(types, class, Breadth::Small)?).filter(|values| !values.is_empty()),
        None => default_values(types.project, name, kind)?,
    };

    Ok(values.map(|values| values.into_iter().chain(kind.nullable.then_some(Value::Null)).collect()))
}

pub(crate) fn object_default(project: &Project, class: &str, takes_null: bool) -> Result<Option<Value>> {
    let options = ModelOptions::default();
    let types = Types::new(project, &options);
    if types.named(class)?.kind != Kind::Object {
        return Ok(None);
    }

    argument_value(project, &types, class, Some(&Hint::Name(class.into())), takes_null, &mut HashSet::new())
}

pub(crate) fn object_alternatives(types: &Types, class: &str, breadth: Breadth) -> Result<Vec<Value>> {
    let Some(value) = object_default(types.project, class, false)? else { return Ok(vec![]) };
    let read = types.reads.vary(types.project, class)?;

    match breadth.is_wide() {
        true => object_values(types, class, value, &read, breadth),
        false => few_object_values(types, class, value, &read),
    }
}

fn alternatives(project: &Project, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    let mut values = match (kind.kind, kind.class.as_deref()) {
        (Kind::Enum, Some(class)) => largest_cases(project.cases(class)?),
        (Kind::Bool, Some("true")) => vec![true.into()],
        (Kind::Bool, Some("false")) => vec![false.into()],
        (Kind::Bool, _) => vec![true.into(), false.into()],
        (Kind::Int, _) => breadth.integers(),
        (Kind::Array, _) if breadth.is_wide() => vec![Value::Array(vec![]), elements(project, name, kind, breadth)?],
        (Kind::Array, _) => vec![Value::Array(vec![])],
        (Kind::Object, Some(class)) => object_default(project, class, false)?.into_iter().collect(),
        _ => default_value(name, kind.kind).into_iter().collect(),
    };
    if kind.nullable && !values.contains(&Value::Null) {
        values.insert(0, Value::Null);
    }
    if values.is_empty() {
        let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
        return Err(Error::Project(format!("Set the results of {name}. {}", Action::Give(&shape).text())));
    }

    Ok(values)
}

fn result_alternatives(types: &Types, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    if kind.kind == Kind::Array && breadth.is_wide() {
        return array_result_alternatives(types, name, kind, breadth);
    }
    let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Object) else {
        return alternatives(types.project, name, kind, breadth);
    };
    let null = kind.nullable.then_some(Value::Null);

    Ok(null.into_iter().chain(object_alternatives(types, class, breadth)?).collect())
}

fn array_result_alternatives(types: &Types, name: &str, kind: &Type, breadth: Breadth) -> Result<Vec<Value>> {
    let mut values = alternatives(types.project, name, kind, breadth)?;
    let doc = types.documented_results.borrow().get(name).cloned();
    if let (Some(documented), Some(list)) = (doc.map(|doc| list_value(types, name, Some(&doc), breadth)).transpose()?.flatten(), values.last_mut()) {
        *list = documented;
    }

    Ok(values)
}

fn many_cases(project: &Project, kind: &Type) -> Result<Option<String>> {
    match (kind.kind, kind.class.as_deref()) {
        (Kind::Enum, Some(enumeration)) if project.cases(enumeration)?.len() > ENUM_CASES => Ok(Some(enumeration.to_string())),
        _ => Ok(None),
    }
}

pub(crate) fn largest_cases(mut cases: Vec<Value>) -> Vec<Value> {
    if cases.len() > ENUM_CASES {
        cases.drain(1..cases.len() - 1);
    }

    cases
}

fn element(project: &Project, name: &str, list: &Type) -> Value {
    let declared = list.element.as_ref().and_then(|element| alternatives(project, name, element, Breadth::Small).ok());

    declared.and_then(|values| values.into_iter().find(|value| !value.is_null())).unwrap_or_else(|| 1.into())
}

fn elements(project: &Project, name: &str, list: &Type, breadth: Breadth) -> Result<Value> {
    breadth.list(project, &list.element_or_mixed(), element(project, name, list))
}

pub(crate) fn default_value(name: &str, kind: Kind) -> Option<Value> {
    match kind {
        Kind::Null => Some(Value::Null),
        Kind::Bool => Some(true.into()),
        Kind::Int => Some(1.into()),
        Kind::String => Some(name.into()),
        _ => None,
    }
}

pub(crate) fn declared_messages(project: &Project, class: &str, options: &ModelOptions) -> Result<(ModelOptions, bool, Vec<String>, Vec<String>)> {
    let workflow = project.workflow(class)?;
    let types = Types::new(project, options);
    types.instance.replace(class.into());
    let mut world = options.clone();
    let mut combined = false;
    let mut capped = vec![];
    let mut left_out = vec![];
    let constants = compared_constants(project, class, &[])?;
    let registrations = project.registrations(class)?;
    for (kind, messages, methods) in [("signal", &mut world.signals, &workflow.signals), ("update", &mut world.updates, &workflow.updates)] {
        let mut handlers = vec![];
        for (name, handler) in methods {
            handlers.push((Some(name.clone()), project.method(class, handler)?));
        }
        for registration in registrations.iter().filter(|registration| registration.kind == kind && !registration.is_dynamic) {
            handlers.push((registration.name.clone(), registration.handler.clone()));
        }
        for (name, handler) in handlers {
            let alternatives = match &handler {
                Some(method) => parameter_alternatives(&types, method, &constants, options)?,
                None => None,
            };
            if let (Some(name), Some(alternatives), Some(method)) = (&name, alternatives, &handler) {
                combined |= alternatives.iter().filter(|values| values.len() > 1).count() > 1;
                messages.entry(name.clone()).or_insert_with(|| one_change_at_a_time(&alternatives));
                for parameter in &method.parameters {
                    if let Some(enumeration) = many_cases(project, &types.declared(parameter.hint.as_ref())?)?
                        && !capped.contains(&enumeration)
                    {
                        capped.push(enumeration);
                    }
                }
            } else {
                left_out.push(name.map_or_else(|| format!("a {kind} with a name that the code calculates"), |name| format!("the {kind} {name}")));
            }
        }
        for registration in registrations.iter().filter(|registration| registration.kind == kind && registration.is_dynamic) {
            let Some(values) = registration.handler.as_ref().map(|handler| read_values(&types, handler, options.breadth)).transpose()?.flatten() else {
                left_out.push(format!("each {kind} of the dynamic handler"));
                continue;
            };
            let compared = registration.handler.as_ref().and_then(|handler| constants.get(&Input::Argument(handler.name.clone(), 0)));
            let names = compared.into_iter().flatten().filter_map(Value::as_str).chain([OTHER_NAME]);
            for name in names {
                messages.entry(name.into()).or_insert_with(|| one_change_at_a_time(&values));
            }
        }
    }
    world.max_messages = world.max_messages.max(world.signals.len() + world.updates.len());

    Ok((world, combined, capped, left_out))
}

fn read_values(types: &Types, handler: &Rc<Function>, breadth: Breadth) -> Result<Option<Vec<Vec<Value>>>> {
    let Some(values) = handler.parameters.get(1) else { return Ok(Some(vec![])) };
    let environment = Environment::new("", String::new(), handler.clone(), HashMap::new(), None);
    let mut reads = vec![];
    for statement in &handler.body {
        statement.any(&mut |node| {
            if let Node::Method { owner, name, arguments } = node
                && name == "getValue"
                && matches!(&owner.node, Node::Variable(owner) if *owner == values.name)
            {
                reads.push(arguments.clone());
            }
            false
        });
    }
    let mut kinds: Vec<Option<Type>> = vec![];
    for arguments in &reads {
        let index = argument(arguments, 0, "index").and_then(|index| types.project.evaluate(index, "").ok()?.as_u64());
        let Some(index) = index.filter(|index| *index < MAX_READ_VALUES).map(|index| index as usize) else { return Ok(None) };
        kinds.resize(kinds.len().max(index + 1), None);
        kinds[index] = Some(types.payload_type(arguments, &environment)?);
    }
    let mut found = vec![];
    for kind in kinds {
        found.push(match kind {
            Some(kind) if kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Array]) => alternatives(types.project, "value", &kind, breadth)?,
            Some(kind) if !kind.is_opaque() || kind.class.is_some() => return Ok(None),
            _ => vec![Value::Null],
        });
    }

    Ok(Some(found))
}

fn parameter_alternatives(types: &Types, method: &Function, constants: &Constants, options: &ModelOptions) -> Result<Option<Vec<Vec<Value>>>> {
    let (project, breadth) = (types.project, options.breadth);
    let mut parameters = vec![];
    for (index, parameter) in method.parameters.iter().take_while(|parameter| !parameter.variadic).enumerate() {
        let kind = types.declared(parameter.hint.as_ref())?;
        parameters.push(match kind.kind {
            Kind::Object | Kind::Mixed => match argument_value(project, types, &parameter.name, parameter.hint.as_ref(), false, &mut HashSet::new())? {
                Some(value) => message_values(types, &kind, value, breadth)?,
                None if options.known_messages => return Ok(None),
                None => break,
            },
            _ => with_constants(alternatives(project, &parameter.name, &kind, breadth)?, &kind, constants.get(&Input::Argument(method.name.clone(), index))),
        });
    }

    Ok(Some(parameters))
}

fn message_values(types: &Types, kind: &Type, value: Value, breadth: Breadth) -> Result<Vec<Value>> {
    let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Object) else { return Ok(vec![value]) };
    let Some(base) = object_default(types.project, class, false)? else { return Ok(vec![value]) };
    let public = types.project.properties(class)?.into_iter().filter(|property| property.is_public).map(|property| property.name);
    let values = if breadth.is_wide() { object_values(types, class, base, &public.collect::<Vec<_>>(), breadth)? } else { vec![base] };

    Ok(kind.nullable.then_some(Value::Null).into_iter().chain(values).collect())
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Input {
    Argument(String, usize),
    Result(String),
}

type Constants = HashMap<Input, Vec<Value>>;

fn with_constants(mut values: Vec<Value>, kind: &Type, constants: Option<&Vec<Value>>) -> Vec<Value> {
    let fits = |value: &Value| match kind.kind {
        Kind::Int => value.is_i64(),
        Kind::String => value.is_string(),
        _ => false,
    };
    for constant in constants.into_iter().flatten().filter(|constant| fits(constant)) {
        if !values.contains(constant) {
            values.push(constant.clone());
        }
    }

    values
}

fn compared_constants(project: &Project, class: &str, sites: &[(At, String)]) -> Result<Constants> {
    let workflow = project.workflow(class)?;
    let handlers = std::iter::once(&workflow.handler).chain(workflow.signals.iter().chain(&workflow.updates).map(|(_, handler)| handler));
    let mut scan = Scan { project, class, sites, constants: HashMap::new(), variables: HashMap::new() };
    for handler in handlers {
        if let Some(method) = project.method(class, handler)? {
            scan.method(&method)?;
        }
    }
    for registration in project.registrations(class)?.iter() {
        if let Some(handler) = &registration.handler {
            scan.method(handler)?;
        }
    }

    Ok(scan.constants)
}

struct Scan<'a> {
    project: &'a Project,
    class: &'a str,
    sites: &'a [(At, String)],
    constants: Constants,
    variables: HashMap<String, Input>,
}

impl Scan<'_> {
    fn method(&mut self, method: &Function) -> Result<()> {
        self.variables =
            method.parameters.iter().enumerate().map(|(index, parameter)| (parameter.name.clone(), Input::Argument(method.name.clone(), index))).collect();
        self.statements(&method.body)
    }

    fn statements(&mut self, statements: &[Line]) -> Result<()> {
        for statement in statements {
            match &statement.kind {
                Statement::Expression(expression) | Statement::Return(Some(expression)) => self.expression(expression)?,
                Statement::If { clauses, otherwise } => {
                    for (condition, body) in clauses {
                        self.expression(condition)?;
                        self.statements(body)?;
                    }
                    self.statements(otherwise)?;
                }
                Statement::For { init, conditions, advance, body } => {
                    for expression in init.iter().chain(conditions).chain(advance) {
                        self.expression(expression)?;
                    }
                    self.statements(body)?;
                }
                Statement::DoWhile { body, condition } => {
                    self.statements(body)?;
                    self.expression(condition)?;
                }
                Statement::Foreach { array, body, .. } => {
                    self.expression(array)?;
                    self.statements(body)?;
                }
                Statement::Try { body, catches, finally } => {
                    self.statements(body)?;
                    for caught in catches {
                        self.statements(&caught.body)?;
                    }
                    if let Some(finally) = finally {
                        self.statements(finally)?;
                    }
                }
                Statement::Switch { subject, cases } => {
                    self.expression(subject)?;
                    let input = self.input(subject);
                    for case in cases {
                        if let (Some(input), Some(condition)) = (&input, &case.condition) {
                            self.record(input, condition, None, false)?;
                        }
                        self.statements(&case.body)?;
                    }
                }
                Statement::Block(body) => self.statements(body)?,
                _ => {}
            }
        }

        Ok(())
    }

    fn expression(&mut self, expression: &Expr) -> Result<()> {
        match &expression.node {
            Node::Assign(target, value) => {
                self.expression(value)?;
                if let Node::Variable(name) = &target.node {
                    match self.input(value).filter(|input| matches!(input, Input::Result(_))) {
                        Some(input) => self.variables.insert(name.clone(), input),
                        None => self.variables.remove(name),
                    };
                }
            }
            Node::Binary(operator, left, right) => {
                self.expression(left)?;
                self.expression(right)?;
                let compared = |operator: Operator| match operator {
                    Operator::Equal | Operator::NotEqual | Operator::Identical | Operator::NotIdentical => Some(None),
                    Operator::Greater | Operator::LessOrEqual => Some(Some(1)),
                    Operator::Less | Operator::GreaterOrEqual => Some(Some(-1)),
                    _ => None,
                };
                if let Some(step) = compared(*operator) {
                    if let Some(input) = self.input(left) {
                        self.record(&input, right, step, false)?;
                    }
                    if let Some(input) = self.input(right) {
                        self.record(&input, left, step, true)?;
                    }
                }
            }
            Node::Match { subject, arms, default } => {
                self.expression(subject)?;
                let input = self.input(subject);
                for arm in arms {
                    for condition in &arm.conditions {
                        if let Some(input) = &input {
                            self.record(input, condition, None, false)?;
                        }
                    }
                    self.expression(&arm.body)?;
                }
                if let Some(default) = default {
                    self.expression(default)?;
                }
            }
            Node::Function { name, fallback, arguments } => {
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
                if let [needle, haystack, ..] = arguments.as_slice()
                    && fallback.as_deref().unwrap_or(name).eq_ignore_ascii_case("in_array")
                    && let (Some(input), Node::Array(items)) = (self.input(&needle.value), &haystack.value.node)
                {
                    for item in items.iter().flatten() {
                        self.record(&input, &item.value, None, false)?;
                    }
                }
            }
            Node::Compound(_, target, value) => {
                self.expression(target)?;
                self.expression(value)?;
            }
            Node::Not(inner) | Node::Negate(inner) | Node::Cast(_, inner) | Node::Empty(inner) | Node::Throw(inner) | Node::YieldFrom(inner) => {
                self.expression(inner)?
            }
            Node::Yield(Some(inner)) => self.expression(inner)?,
            Node::Ternary { condition, then, otherwise } => {
                self.expression(condition)?;
                self.expression(then)?;
                self.expression(otherwise)?;
            }
            Node::Method { owner, arguments, .. } => {
                self.expression(owner)?;
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
            }
            Node::StaticMethod { arguments, .. } | Node::New { arguments, .. } => {
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn input(&self, expression: &Expr) -> Option<Input> {
        match &expression.node {
            Node::Variable(name) => self.variables.get(name).map(|input| match input {
                Input::Argument(method, index) => Input::Argument(method.clone(), *index),
                Input::Result(name) => Input::Result(name.clone()),
            }),
            Node::Yield(Some(call)) => {
                let names: IndexSet<&String> =
                    self.sites.iter().filter(|(at, _)| at.line == call.at.line && at.file == call.at.file).map(|(_, name)| name).collect();
                match names.into_iter().collect::<Vec<_>>().as_slice() {
                    [name] => Some(Input::Result((*name).clone())),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn record(&mut self, input: &Input, constant: &Expr, step: Option<i64>, reversed: bool) -> Result<()> {
        if !matches!(constant.node, Node::Int(_) | Node::String(_) | Node::Negate(_) | Node::ClassConstant { .. }) {
            return Ok(());
        }
        let value = self.project.evaluate(constant, self.class)?;
        let step = step.map(|step| if reversed { -step } else { step });
        let neighbour = value.as_i64().zip(step).and_then(|(value, step)| value.checked_add(step)).map(Value::from);
        let key = match input {
            Input::Argument(method, index) => Input::Argument(method.clone(), *index),
            Input::Result(name) => Input::Result(name.clone()),
        };
        let values = self.constants.entry(key).or_default();
        for value in std::iter::once(value).filter(|value| value.is_i64() || value.is_string()).chain(neighbour) {
            if !values.contains(&value) {
                values.push(value);
            }
        }

        Ok(())
    }
}

fn one_change_at_a_time(alternatives: &[Vec<Value>]) -> Vec<Vec<Value>> {
    let first: Vec<Value> = alternatives.iter().map(|values| values[0].clone()).collect();
    let mut variants = vec![first.clone()];
    for (index, values) in alternatives.iter().enumerate() {
        for value in &values[1..] {
            let mut variant = first.clone();
            variant[index] = value.clone();
            variants.push(variant);
        }
    }

    variants
}

pub(crate) fn workflow_arguments(project: &Project, class: &str, options: &ModelOptions, engine: Engine) -> Result<Arguments> {
    arguments_of(&Types::new(project, options), class, options, engine)
}

fn arguments_of(types: &Types, class: &str, options: &ModelOptions, engine: Engine) -> Result<Arguments> {
    let project = types.project;
    let handler = project.workflow(class)?.handler;
    let method = project.start_method(class)?.ok_or_else(|| Error::Project(format!("The method {class}::{handler}() does not exist.")))?;
    if is_dynamic_start(&method) {
        return Ok(options.arguments.clone());
    }
    if !options.arguments_omitted || !matches!(&options.arguments, Arguments::List(values) if values.is_empty()) {
        let count = method.parameters.len();
        for (tuple, values) in options.arguments.tuples() {
            if let Some(extra) = values.get(count).filter(|_| !method.parameters.iter().any(|parameter| parameter.variadic)) {
                let source = tuple.map_or("The option \"arguments\"".to_string(), |name| format!("The tuple {name} of the option \"arguments\""));
                let noun = if count == 1 { "parameter" } else { "parameters" };
                return Err(Error::Project(format!(
                    "{source} has {} values, but the workflow method {class}::{handler}() has {count} {noun}. Remove the extra values. The first extra value is {extra} at position {}.",
                    values.len(),
                    count + 1
                )));
            }
        }
        return Ok(options.arguments.clone());
    }
    let mut values = vec![];
    let is_audit = engine == Engine::Model && options.alternatives == Some(Alternatives::Types);
    for parameter in method.parameters.iter().take_while(|parameter| !parameter.variadic) {
        let given = argument_value(project, types, &parameter.name, parameter.hint.as_ref(), engine == Engine::Run, &mut HashSet::new())?;
        if is_audit && given.is_none() {
            break;
        }
        let value = match &parameter.default {
            Some(default) => match &default.node {
                Node::New { .. } => break,
                Node::ClassConstant { class: owner, name }
                    if engine == Engine::Run
                        && project
                            .find(owner)?
                            .is_some_and(|class| class.kind == ClassKind::Enum && class.constants.iter().any(|case| case.is_case && case.name == *name)) =>
                {
                    serde_json::json!({"name": name})
                }
                _ => match project.evaluate(default, class)? {
                    Value::Number(number) if engine == Engine::Run && is_float(parameter.hint.as_ref()) => {
                        number.as_f64().map_or(Value::Number(number), Value::from)
                    }
                    value => value,
                },
            },
            None => match given {
                Some(value) => value,
                None => break,
            },
        };
        values.push(value);
    }
    if is_audit {
        return start_variants(class, &method, types, values, options.breadth);
    }
    Ok(Arguments::List(values))
}

fn start_variants(class: &str, method: &Function, types: &Types, values: Vec<Value>, breadth: Breadth) -> Result<Arguments> {
    let project = types.project;
    let constants = compared_constants(project, class, &[])?;
    let mut tuples = IndexMap::new();
    for (index, parameter) in method.parameters.iter().enumerate().take(values.len()) {
        let kind = types.declared(parameter.hint.as_ref())?;
        let added = match (kind.kind, kind.class.as_deref()) {
            (Kind::Enum, Some(enumeration)) if breadth.is_wide() => {
                largest_cases(project.cases(enumeration)?).iter().map(|case| json!({"name": case["name"]})).collect()
            }
            (Kind::Array, _) if breadth.is_wide() => vec![elements(project, &parameter.name, &kind, breadth)?],
            (Kind::Int, _) if breadth.is_wide() => alternatives(project, &parameter.name, &kind, breadth)?,
            (Kind::Object, Some(object)) if breadth.is_wide() && project.is_own(object) => match object_default(project, object, false)? {
                Some(base) => object_values(types, object, base, &types.reads.vary(project, object)?, breadth)?,
                None => vec![],
            },
            (Kind::Bool | Kind::String, _) if breadth.is_wide() && (kind.nullable || kind.kind == Kind::Bool) => {
                alternatives(project, &parameter.name, &kind, breadth)?
            }
            _ => vec![],
        };
        for constant in with_constants(added, &kind, constants.get(&Input::Argument(method.name.clone(), index))) {
            if constant != values[index] {
                let mut changed = values.clone();
                changed[index] = constant;
                tuples.insert(format!("Start{}", tuples.len() + 1), changed);
            }
        }
    }
    if tuples.is_empty() {
        return Ok(Arguments::List(values));
    }
    tuples.insert_before(0, "Start0".into(), values);

    Ok(Arguments::Named(tuples))
}

const ARRAY_INPUT: &str = "other elements of an array input";

fn public_enums(project: &Project, types: &Types, class: &str) -> Result<Vec<(String, String)>> {
    let mut enums = vec![];
    for property in project.properties(class)?.into_iter().filter(|property| property.is_public) {
        if let Type { kind: Kind::Enum, class: Some(enumeration), .. } = types.declared(property.hint.as_ref())? {
            enums.push((property.name, enumeration));
        }
    }

    Ok(enums)
}

fn is_float(hint: Option<&Hint>) -> bool {
    match hint {
        Some(Hint::Nullable(inner)) => is_float(Some(inner)),
        Some(Hint::Name(kind)) => kind == "float",
        _ => false,
    }
}

pub(crate) fn argument_value(
    project: &Project,
    types: &Types,
    name: &str,
    hint: Option<&Hint>,
    takes_null: bool,
    active: &mut HashSet<String>,
) -> Result<Option<Value>> {
    let class = match hint {
        Some(Hint::Nullable(_)) if takes_null => return Ok(Some(Value::Null)),
        Some(Hint::Nullable(inner)) => return Ok(argument_value(project, types, name, Some(inner), takes_null, active)?.map(|_| Value::Null)),
        Some(Hint::Name(kind)) if kind == "float" => return Ok(Some(1.0.into())),
        Some(Hint::Name(kind)) if kind == "false" => return Ok(Some(false.into())),
        Some(Hint::Name(class)) => class,
        _ => return Ok(None),
    };
    let kind = types.named(class)?.kind;
    if kind == Kind::Array {
        return Ok(Some(Value::Array(vec![])));
    }
    if !project.is_own(class) {
        return Ok(default_value(name, kind));
    }
    let definition = project.class(class)?;
    if definition.kind == ClassKind::Enum {
        let Some(case) = definition.constants.iter().find(|case| case.is_case) else { return Ok(None) };
        return Ok(Some(serde_json::json!({"name": case.name})));
    }
    if kind != Kind::Object || !active.insert(class.clone()) {
        return Ok(None);
    }
    let mut fields = serde_json::Map::new();
    for property in project.properties(class)?.into_iter().filter(|property| property.is_public) {
        if !takes_null && !has_element(types, &property)? {
            return Ok(None);
        }
        let value = match property.default {
            Some(default) if types.is_unknown_constant(&default, class) => continue,
            Some(default) => project.evaluate(&default, class)?,
            None => match argument_value(project, types, &property.name, property.hint.as_ref(), takes_null, active)? {
                Some(value) => value,
                None => return Ok(None),
            },
        };
        fields.insert(property.name, value);
    }
    active.remove(class);
    Ok(Some(fields.into()))
}

fn errors<'a>(project: &Project, options: &ModelOptions, compiler: &mut Compiler, names: impl Iterator<Item = &'a String>) -> Result<Vec<(String, String)>> {
    compiler.questions.ask_of_catches(compiler.caught.values());
    let mut result = vec![];
    for name in names {
        let Some(failures) = options.operation(&options.failures, name) else { continue };
        let calls = compiler.limits.get(name).cloned().unwrap_or_else(|| vec![Limits::default()]);
        let mut worlds = vec![vec![]; calls.len()];
        for given in failures {
            for (index, limits) in calls.iter().enumerate() {
                worlds[index].push(compiler.questions.worlds(given, limits, &|class, target| project.is_a(class, target))?);
            }
            if worlds.iter().all(|worlds| worlds.last().is_some_and(Vec::is_empty)) {
                return Err(Error::Project(failures::impossible(name, given, &calls)));
            }
        }
        for (index, worlds) in worlds.iter().enumerate() {
            result.push((call_of(name, &calls, index), tla::set(worlds.concat())));
        }
    }

    Ok(result)
}

fn lost_errors(project: &Project, options: &ModelOptions, compiler: &Compiler) -> Result<Vec<(String, String)>> {
    let mut result = vec![];
    for (name, calls) in compiler.limits.iter().filter(|_| options.lost_attempts > 0) {
        for (index, limits) in calls.iter().enumerate().filter(|(_, limits)| limits.operation == limits::Operation::Activity) {
            let worlds = compiler.questions.lost_worlds(limits, &|class, target| project.is_a(class, target))?;
            result.push((call_of(name, calls, index), tla::set(worlds)));
        }
    }

    Ok(result)
}

fn call_of(name: &str, calls: &[Limits], index: usize) -> String {
    let limits = if calls.len() > 1 { format!(" /\\ limits = {index}") } else { String::new() };

    format!("name = {}{limits}", tla::string(name))
}

fn throwables<'a>(compiler: &'a Compiler) -> IndexMap<&'a str, &'a str> {
    let failures = failures::CLASSES.iter().map(|class| (short_name(class), *class));

    compiler.throwables.iter().map(|(name, class)| (name.as_str(), class.as_str())).chain(failures).collect()
}

fn subclasses(project: &Project, compiler: &Compiler) -> Result<Vec<String>> {
    let classes = throwables(compiler);
    let mut result = vec![];
    let errors = ("PhpErrors".to_string(), "Error".to_string());
    for (name, caught) in compiler.caught.iter().chain([(&errors.0, &errors.1)]) {
        let mut names = vec![];
        for (short, class) in &classes {
            if project.is_a(class, caught)? {
                names.push(tla::string(short));
            }
        }
        result.push(format!("{name} == {}", tla::set(names)));
    }

    Ok(result)
}

fn reachable(compiler: &mut Compiler) -> Vec<String> {
    let finals: IndexMap<String, String> = compiler.blocks.keys().map(|name| (name.clone(), skip_jumps(name, compiler))).collect();
    for block in compiler.blocks.values_mut() {
        for target in &mut block.targets {
            let last = &finals[target.as_str()];
            for (name, value) in &mut block.exit {
                if matches!(*name, "next" | "catch") {
                    *value = value.replace(&tla::string(target), &tla::string(last));
                }
            }
            target.clone_from(last);
        }
    }

    let mut visited = HashSet::new();
    let mut queue: Vec<_> = compiler.routines.iter().map(|routine| routine.entry.clone()).collect();
    while let Some(name) = queue.pop() {
        if visited.insert(name.clone()) {
            queue.extend(compiler.blocks[&name].targets.iter().cloned());
        }
    }

    compiler.blocks.keys().filter(|name| visited.contains(*name)).cloned().collect()
}

fn skip_jumps(name: &str, compiler: &Compiler) -> String {
    let mut seen = HashSet::new();
    let mut name = name;
    while seen.insert(name) && compiler.blocks[name].is_jump() {
        name = &compiler.blocks[name].targets[0];
    }

    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(class: &str, settings: Value) -> Value {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        json!(Model::convert(&project, class, &serde_json::from_value(settings).unwrap()).unwrap().positions)
    }

    #[test]
    fn evaluation_error_of_the_checker_is_not_a_memory_limit() {
        use std::os::unix::process::ExitStatusExt;
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let model = Model::convert(&project, "App\\TimerWorkflow", &ModelOptions::default()).unwrap();
        let directory = children::directory("evaluation").unwrap();
        let stdout = directory.join(CHECKER_OUTPUT);
        std::fs::write(&stdout, r#"{"status":"error","message":"Evaluation of F exceeded the maximum recursion depth."}"#).unwrap();
        let output = Finished { status: std::process::ExitStatus::from_raw(255 << 8), stdout, stderr: vec![] };
        let message = "Evaluation of F exceeded the maximum recursion depth.\nThis is an error of the model checker. Report it together with the workflow and the options.";
        let report = model.report(&Ok(output), true);
        children::remove(&directory);

        assert_eq!(report, Some(json!({ "status": "error", "message": message })));
    }

    #[test]
    fn trace_of_a_minimum_version_start_names_the_minimum_version() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php/audit/inputs")).unwrap();
        let options = ModelOptions { minimum_versions: Some("StandardStarts_tick".into()), ..serde_json::from_value(json!({"standard": true})).unwrap() };
        let directory = children::directory("minimum").unwrap();
        let outcomes = Cases::convert(&project, "Example\\Inputs\\Paced", &options).unwrap().check(&directory).unwrap();
        children::remove(&directory);

        assert_eq!(
            crate::report::report("Example\\Inputs\\Paced", &options, &outcomes),
            "Example\\Inputs\\Paced   engine: model\n  holds         StandardStarts_tick\n      1. start() with the minimum version of each getVersion() call\n         -> ExecuteActivity tick() at src/Paced.php:22\n\n1 checks: 1 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors"
        );
    }

    #[test]
    fn activity_calls_keep_their_lines() {
        assert_eq!(
            positions("App\\MoneyTransferWorkflow", json!({ "arguments": ["A", "B", "ref", 10] })),
            json!({
                "ExecuteActivity withdraw": ["workflows/MoneyTransferWorkflow.php:29"],
                "ExecuteActivity deposit": ["workflows/MoneyTransferWorkflow.php:30"],
                "CompleteWorkflow ": ["workflows/MoneyTransferWorkflow.php:27"]
            })
        );
    }

    #[test]
    fn repeated_operation_of_two_lines_has_no_place() {
        let places = ["src/Pay.php:12".to_string(), "src/Pay.php:20".to_string()];
        let positions = [("NewTimer ".to_string(), places.to_vec()), ("ExecuteActivity pay".to_string(), places[1..].to_vec())].into();
        let operations = [("timer", ""), ("activity", "pay"), ("timer", ""), ("activity", "pay")];

        assert_eq!(repeated(&operations, &positions), Some("timer, pay in Pay.php:20".to_string()));
    }

    #[test]
    fn repeated_operation_of_vendor_code_has_no_place() {
        let positions = [("NewTimer ".to_string(), vec!["vendor/acme/lib/Wait.php:12".to_string()])].into();

        assert_eq!(repeated(&[("timer", ""), ("timer", "")], &positions), Some("timer".to_string()));
    }

    #[test]
    fn a_timer_keeps_its_line() {
        assert_eq!(
            positions("App\\TimerWorkflow", json!({})),
            json!({ "NewTimer ": ["workflows/TimerWorkflow.php:20"], "CompleteWorkflow ": ["workflows/TimerWorkflow.php:22"] })
        );
    }

    #[test]
    fn a_child_workflow_and_its_signal_keep_their_lines() {
        assert_eq!(
            positions("App\\ParentWorkflow", json!({ "arguments": ["Ann"], "results": { "Child": ["Ann: go"] } })),
            json!({
                "PhpError BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow or signal method named \"run\"": ["workflows/ParentWorkflow.php:18"],
                "ExecuteChildWorkflow Child": ["workflows/ParentWorkflow.php:18"],
                "PhpError BadMethodCallException: The given stub class \"App\\ChildWorkflow\" does not contain a workflow method named \"unblock\"": ["workflows/ParentWorkflow.php:19"],
                "SignalExternalWorkflow unblock": ["workflows/ParentWorkflow.php:19"],
                "CompleteWorkflow ": ["workflows/ParentWorkflow.php:21"]
            })
        );
    }

    #[test]
    fn a_side_effect_keeps_its_line() {
        assert_eq!(
            positions("App\\RecordedEffectWorkflow", json!({ "arguments": ["A", "B", "ref", 10] })),
            json!({
                "SideEffect ": ["workflows/RecordedEffectWorkflow.php:29"],
                "ExecuteActivity withdraw": ["workflows/RecordedEffectWorkflow.php:30"],
                "ExecuteActivity deposit": ["workflows/RecordedEffectWorkflow.php:31"],
                "CompleteWorkflow ": ["workflows/RecordedEffectWorkflow.php:27"]
            })
        );
    }

    #[test]
    fn continue_as_new_keeps_its_line() {
        assert_eq!(
            positions("App\\ContinueAsNewWorkflow", json!({ "arguments": [1, 2] })),
            json!({
                "ExecuteActivity process": ["workflows/ContinueAsNewWorkflow.php:18"],
                "CompleteWorkflow ": ["workflows/ContinueAsNewWorkflow.php:21"],
                "ContinueAsNew ContinueAsNew": ["workflows/ContinueAsNewWorkflow.php:24"]
            })
        );
    }

    #[test]
    fn a_throw_keeps_its_line_for_its_class() {
        assert_eq!(positions("App\\MessageWorkflow", json!({})), json!({ "CompleteWorkflow RuntimeException": ["workflows/MessageWorkflow.php:16"] }));
    }

    fn one_check_per_run(model: &Model, directory: &Path) -> Result<Vec<Outcome>> {
        model.save(directory)?;
        model.outcomes(directory, HashMap::new())
    }

    fn compare(name: &str, class: &str, settings: Value) {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let cases = Cases::convert(&project, class, &serde_json::from_value(settings).unwrap()).unwrap();
        let directory = crate::children::directory(name).unwrap();

        let scheduled = cases.check(&directory.join("scheduled")).unwrap();
        let mut alone = one_check_per_run(&cases.world, &directory.join("alone")).unwrap();
        for (name, model) in &cases.cases {
            alone.extend(one_check_per_run(model, &directory.join("alone").join(name)).unwrap());
        }
        sort(&mut alone, &cases.order);
        std::fs::remove_dir_all(&directory).unwrap();

        assert_eq!(serde_json::to_value(&scheduled).unwrap(), serde_json::to_value(&alone).unwrap());
    }

    #[test]
    fn scheduled_checks_give_the_outcomes_of_one_check_per_run() {
        compare(
            "unbounded",
            "App\\MoneyTransferWorkflow",
            json!({
                "arguments": ["A", "B", "ref", 10],
                "failures": { "deposit": ["closed"], "withdraw": ["no funds"] },
                "standard": true,
                "rules": {
                    "NoPanic": { "never": { "status": "stuck" } },
                    "NeverFails": { "never": { "status": "failed" } },
                    "NeverCompletes": { "never": { "status": "completed" } },
                    "FailedDeposit": { "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } },
                    "CancelledDeposit": { "when": { "condition": { "cancelled": "deposit" }, "then": { "status": "cancelled" } } },
                    "Completes": { "eventually": { "status": "completed" } },
                    "Continues": { "reachable": { "status": "continued" } },
                    "Fails": { "reachable": { "status": "failed" } },
                    "DepositWorks": { "given": { "failures": { "deposit": [] } }, "never": { "failed": "deposit" } },
                    "WithdrawWorks": { "given": { "failures": { "withdraw": [] } }, "never": { "status": "completed" } }
                }
            }),
        );
    }

    #[test]
    fn scheduled_bounded_checks_give_the_outcomes_of_one_check_per_run() {
        compare(
            "bounded",
            "App\\MoneyTransferWorkflow",
            json!({
                "arguments": ["A", "B", "ref", 10],
                "failures": { "deposit": ["closed"] },
                "maxOperations": 1,
                "standard": { "given": { "failures": { "deposit": [] } } },
                "rules": {
                    "Completes": { "eventually": { "status": "completed" } },
                    "Deposits": { "leadsTo": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } },
                    "NoPanic": { "never": { "status": "stuck" } },
                    "NeverFails": { "never": { "status": "failed" } }
                }
            }),
        );
    }

    #[test]
    fn checks_that_one_witness_answers_share_its_report() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let settings = json!({
            "arguments": ["A", "B", "ref", 10],
            "rules": {
                "Withdraws": { "reachable": { "started": "withdraw" } },
                "AlsoWithdraws": { "reachable": { "started": "withdraw" } },
                "Deposits": { "reachable": { "started": "deposit" } }
            }
        });
        let model = Model::convert(&project, "App\\MoneyTransferWorkflow", &serde_json::from_value(settings).unwrap()).unwrap();
        let directory = crate::children::directory("shared").unwrap();
        model.save(&directory).unwrap();

        let answers = model.started(&directory, false, model.checks.iter().filter_map(|check| check.started.as_deref().map(|name| (check, name))).collect());
        std::fs::remove_dir_all(&directory).unwrap();

        assert!(Rc::ptr_eq(&answers["Withdraws"], &answers["AlsoWithdraws"]));
    }

    #[test]
    fn scheduled_operation_starts_give_the_outcomes_of_one_check_per_run() {
        compare("starts", "App\\TripBookingWorkflow", json!({ "arguments": ["Anna"], "failures": {}, "standard": true }));
    }
}
