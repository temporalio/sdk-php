mod registered;
mod supposed;
mod worlds;

use crate::checks::{self, Check, standard};
use crate::entry::{Handler, VALIDATOR, entries, handlers, start};
use crate::export::{self, quoted};
use crate::library::Library;
use crate::php::Php;
use crate::table::Table;
use crate::workflow::Workflow;
use crate::world::{Asked, Breadth, Deliveries, Delivery, Facts, Given, Operation, PHP_ERROR, Questions, Results, asks, followed, subclasses, text};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Instruction, Line};
use twa_ir::values::{Bound, Engine};
use twa_php::bind::Bind;
use twa_php::index::Index;
use twa_php::index::class::Method;
use twa_php::index::source::Origin;

pub const SPECIFICATION: &str = include_str!("world/Specification.tla");
const HEAD: &str = "---- MODULE Model ----\nEXTENDS Objects\n\nVARIABLES state, batch\n\nRECURSIVE Recorded(_)\n\n";
const DESCRIBED: &str = "LET asked == DOMAIN fields \\cap Details IN IF asked = {} THEN failure ELSE [name \\in asked |-> fields[name]] @@ failure";
const WORKFLOW: &str = "[object |-> 1]";

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub operations: usize,
    pub batch: usize,
    pub messages: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub text: String,
    pub checks: Vec<Check>,
    pub unknown: Vec<Unknown>,
    pub silent: Vec<String>,
    pub facts: checks::Facts,
    pub can_warn: bool,
    world: World,
    exceptions: Option<String>,
    pairs: Option<World>,
}

#[derive(Clone, Debug, Default)]
struct World {
    definitions: Vec<(&'static str, String)>,
    program: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unknown {
    pub file: Option<String>,
    pub routine: String,
    pub line: Line,
    pub kind: String,
    pub reason: String,
}

impl Model {
    pub fn of(index: &Index, workflow: &Workflow, limits: Limits) -> Self {
        let bind = Bind::new(index, &Library);
        let main = start(&bind, workflow);
        let mut handlers = handlers(&bind, &workflow.messages());
        let mut engine = Engine::new(&bind, &entries(&bind, workflow, main, &handlers));
        let asked = engine.ask(Asked::default());
        let bound = engine.bound();
        let facts = Facts { index, asked: &asked, links: engine.links(), breadth: Breadth::One };
        let subclasses = subclasses(&bound, &bind);
        let classes = subclasses.keys().cloned().collect();
        let operations = facts.operations(&Questions { classes: &classes, details: &asked.details, names: &bind });
        let is_in_project = |function: &FunctionId| index.unit_with(bind.source(*function)).is_some_and(|unit| unit.origin == Origin::Project);
        let mut world = |breadth| {
            let facts = Facts { breadth, ..facts };
            for handler in &mut handlers {
                handler.deliveries = facts.messages(&handler.message.name, &handler.message.handler, handler.function);
            }
            let starts = facts.starts(&workflow.input, main);
            let inputs = Inputs {
                index,
                subclasses: &subclasses,
                operations: &operations,
                results: facts.results(),
                handlers: &handlers,
                registered: facts.registered(&bind),
                details: &asked.details,
                starts: &starts,
                limits,
            };

            (deliveries(index, &bound, (main, workflow, &starts), &handlers), inputs.definitions().into())
        };
        let (deliveries, definitions) = world(Breadth::One);
        let (pairs, definitions_of_pairs) = world(Breadth::Pairs);
        let php = Php { bind: &bind, used: &asked.used };
        let program = export::program(&bound, &deliveries, &php, false);
        let exceptions = export::program(&bound, &deliveries, &php, true);
        let has_pairs = pairs != deliveries || definitions_of_pairs != definitions;
        let pairs = has_pairs.then(|| World { definitions: definitions_of_pairs, program: export::program(&bound, &pairs, &php, false).text });
        let unknown = unknown(&bound, &deliveries, &php).into_iter().chain(registered::left_out(&bound, &asked, &php)).collect();
        let operations = operations.iter().filter(|(_, own)| !own.is_external).map(|(name, _)| name.clone()).collect();
        let results = facts.results().into_iter().map(|(name, own)| (name, own.into_keys().collect())).collect();
        let facts = checks::Facts {
            operations,
            results,
            cleanups: program.cleanups,
            unknown_cleanups: program.unknown_cleanups,
            claims: program.claims,
            ..asks(&bound, &bind)
        };

        Self::with(
            World { definitions, program: program.text },
            standard(&facts),
            Self {
                unknown,
                silent: exceptions.silent.into_iter().collect(),
                facts,
                can_warn: asked.warned.iter().any(is_in_project),
                exceptions: exceptions.raises.then_some(exceptions.text),
                pairs,
                ..Self::default()
            },
        )
    }

    fn with(world: World, checks: Vec<Check>, rest: Self) -> Self {
        let World { definitions, program } = &world;
        let define = |(name, value): (&str, &String)| format!("{name} == {value}\n\n");
        let defined: String = definitions.iter().map(|(name, value)| define((name, value))).collect();
        let watched: BTreeMap<_, _> = checks.iter().filter_map(|check| check.watches).collect();
        let watched: String = watched.into_iter().map(|(field, start)| format!(" @@ (\"{field}\" :> {start})")).collect();
        let formulas: String = checks.iter().map(|check| define((check.definition(), &check.formula))).collect();
        let text = format!(
            "{HEAD}{defined}{program}Validator(message) == Handler(\"{VALIDATOR}\", message)\n\nWatched == <<>>{watched}\n\n{SPECIFICATION}\n{formulas}====\n"
        );

        Self { text, checks, world, ..rest }
    }
}

fn unknown(bound: &Bound, entries: &[export::Entry], php: &Php<'_>) -> Vec<Unknown> {
    let mut all = vec![];
    for own in followed(bound, entries.iter().map(|entry| entry.context)).into_iter().map(|context| bound.routine(context)) {
        let reached = own.routine.blocks.iter().zip(&own.reached).filter(|(_, is_reached)| **is_reached);
        for step in reached.flat_map(|(block, _)| &block.steps) {
            if let Instruction::Unknown { kind, reason, .. } = &step.instruction {
                all.push(Unknown {
                    file: php.file(own.key.function).as_deref().map(Into::into),
                    routine: own.routine.name.to_string(),
                    line: step.line,
                    kind: kind.to_string(),
                    reason: reason.to_string(),
                });
            }
        }
    }
    all.sort_unstable();
    all.dedup();

    all
}

fn deliveries(index: &Index, bound: &Bound, (main, workflow, starts): (FunctionId, &Workflow, &Deliveries), handlers: &[Handler<'_>]) -> Vec<export::Entry> {
    let context = |function| {
        let context = bound.routines().position(|own| own.key.function == function).expect("a context of the entry");

        ContextId(u32::try_from(context).expect("fewer than 2^32 contexts"))
    };
    let arguments = |method: &Method, values: &[Given]| {
        let unknown = std::iter::repeat_n("Opaque".to_string(), method.signature.parameters.len() - values.len());

        values.iter().map(|given| text(index, &given.value)).chain(unknown).collect::<Vec<_>>()
    };
    let starts = starts.iter().enumerate().map(|(number, values)| export::Entry {
        kind: "workflow",
        condition: if starts.len() == 1 { String::new() } else { format!("message.arguments = \"Start{number}\"") },
        context: context(main),
        arguments: arguments(&workflow.input, values),
    });
    let messages = handlers.iter().flat_map(|handler| {
        handler.deliveries.iter().map(|values| export::Entry {
            kind: handler.kind,
            condition: format!("message = {}", delivery(index, &handler.message.name, values)),
            context: context(handler.function),
            arguments: std::iter::once(WORKFLOW.into()).chain(arguments(&handler.message.handler, values)).collect(),
        })
    });

    starts.chain(messages).collect()
}

fn delivery(index: &Index, name: &str, values: &[Given]) -> String {
    message_text(name, &values.iter().map(|given| text(index, &given.value)).collect::<Vec<_>>())
}

fn message_text(name: &str, arguments: &[String]) -> String {
    format!("({} :> <<{}>>)", quoted(name.as_bytes()), arguments.join(", "))
}

struct Inputs<'w> {
    index: &'w Index,
    subclasses: &'w BTreeMap<String, BTreeSet<String>>,
    operations: &'w BTreeMap<String, Operation>,
    results: Results,
    handlers: &'w [Handler<'w>],
    registered: BTreeSet<Delivery>,
    details: &'w BTreeSet<&'static str>,
    starts: &'w Deliveries,
    limits: Limits,
}

impl Inputs<'_> {
    fn definitions(&self) -> [(&'static str, String); 21] {
        let tuples = if self.starts.len() == 1 { vec![] } else { (0..self.starts.len()).map(|number| format!("\"Start{number}\"")).collect() };

        [
            ("Subclasses", self.subclasses()),
            ("PhpErrors", format!("Subclasses[\"{PHP_ERROR}\"]")),
            ("Details", set(self.details.iter().map(|name| quoted(name.as_bytes())).collect())),
            ("Described(failure, fields)", DESCRIBED.into()),
            ("ForgottenByConditions", "{}".into()),
            ("Signals", self.events("signal")),
            ("Updates", self.events("update")),
            ("Results(name)", cases(self.results.iter().map(|(name, results)| (name, set(results.keys().cloned().collect()))))),
            ("Errors(name, limits)", cases(self.operations.iter().map(|(name, operation)| (name, operation.errors.clone())))),
            ("Supposed(name, event)", self.supposed()),
            ("LostErrors(name, limits)", "{}".into()),
            ("Heap", "<<>>".into()),
            ("Tuples", set(tuples)),
            ("MaxMessages", self.limits.messages.to_string()),
            ("BatchSize", self.limits.batch.to_string()),
            ("Cancellable", "FALSE".into()),
            ("DeferredHandlerStart", "FALSE".into()),
            ("PropagateCancellation", "FALSE".into()),
            ("LostAttempts", "0".into()),
            ("MinimumVersions", "FALSE".into()),
            ("Cut(s)", cut(self.limits.operations)),
        ]
    }

    fn subclasses(&self) -> String {
        let below = self.subclasses.iter().map(|(class, below)| format!("({} :> {})", quote(class), set(below.iter().map(quote).collect())));

        std::iter::once("<<>>".into()).chain(below).collect::<Vec<_>>().join(" @@ ")
    }

    fn events(&self, kind: &str) -> String {
        let event = |message: String| format!("[event |-> \"{kind}\", message |-> {message}]");
        let declared = self
            .handlers
            .iter()
            .filter(|handler| handler.kind == kind)
            .flat_map(|handler| handler.deliveries.iter().map(|values| delivery(self.index, &handler.message.name, values)));
        let registered = self.registered.iter().filter(|own| own.kind == kind).map(|own| message_text(&own.name, &own.arguments));

        set(declared.chain(registered).map(event).collect())
    }
}

fn cases<'c>(values: impl Iterator<Item = (&'c String, String)>) -> String {
    let case = |(name, value)| format!("name = {} -> {value}\n      [] ", quote(name));

    format!("CASE {}OTHER -> {{}}", values.map(case).collect::<String>())
}

fn set(items: Vec<String>) -> String {
    format!("{{{}}}", items.join(", "))
}

fn quote(text: &String) -> String {
    quoted(text.as_bytes())
}

fn cut(operations: usize) -> String {
    format!(
        "s.cut /= {{}} \\/ (s.status \\in {{\"new\", \"running\"}} /\\ Cardinality({{id \\in DOMAIN s.operations : s.operations[id].kind \\notin {{\"childStart\", \"nexusStart\"}}}}) > {operations})"
    )
}
