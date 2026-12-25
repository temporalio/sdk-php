mod accepts;
mod activity;
mod arguments;
mod arrays;
mod assign;
mod assumptions;
mod blocks;
mod child;
mod choices;
mod closures;
mod combinator;
mod comparison;
mod conditions;
mod create;
mod defaults;
mod entry;
mod exceptions;
mod expression;
mod expression_type;
mod failed_start;
mod failure_questions;
mod flow;
mod forget;
mod function;
pub(crate) mod guesses;
mod handler_home;
mod hydrate;
mod initialized;
mod inline;
mod input;
mod interval;
mod items;
mod known_element;
mod leave;
mod library;
mod library_calls;
mod library_result;
mod loop_exit;
mod loops;
mod method;
mod misused;
mod nexus;
mod operation_name;
mod operators;
mod options;
mod order;
mod origin;
mod payload;
mod property;
mod pure;
mod query_sites;
mod reads;
mod recursion;
mod registrations;
mod replay;
mod routine;
mod start;
mod statements;
mod static_method;
mod suspend;
mod text;
mod text_in;
mod truth;
mod variables;
mod versions;
mod whole_input;
mod workflow_method;

use crate::api::failures::Questions;
use crate::api::limits::Limits;
use crate::assumed_calls::AssumedCalls;
use crate::ast::{At, Expr, Function};
use crate::compiler::choices::BackingValues;
use crate::error::{Error, Result};
use crate::found_names::FoundOperations;
use crate::model::LibraryCall;
use crate::project::Project;
use crate::routine::{Block, Frame, Place, Routine};
use crate::sites::Sites;
use crate::types::{Environment, Type, Types};
use blocks::Write;
use closures::Literal;
use forget::Call;
use guesses::{Answer, Guess};
use indexmap::IndexMap;
use loops::Rounds;
use query_sites::QuerySite;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

pub use activity::OPERATION_ORIGIN;
pub(crate) use arguments::call_parts;
pub(crate) use assign::base;
pub(crate) use blocks::CANCEL_EXTERNAL;
pub(crate) use comparison::equal;
pub use comparison::is_loosely_equal;
pub(crate) use conditions::caught_class;
pub(crate) use exceptions::takes_each_error;
pub(crate) use flow::falls_through;
pub(crate) use guesses::Missing;
pub(crate) use interval::{constant_interval, seconds_interval};
pub use leave::RESULT_ORIGIN;
pub(crate) use operators::outside_the_range;
pub(crate) use order::is_write;
pub(crate) use variables::into;

const NO_CATCH: &str = "";
const BLOCK_MARK: char = '\u{1}';
const REFERENCE_ARGUMENT: &str =
    "parameter by reference that is not for a local variable in a call of a method of the same class through $this, self or static";
const VALIDATOR: &str = "validator";
pub const PHP_ERROR: &str = "PhpError";
pub(crate) const WORKFLOW_OBJECT: &str = "Object(1)";
pub const CONSTRUCTOR: &str = "__construct";
pub(crate) const OPAQUE: &str = "Opaque";
pub(crate) const FORGOTTEN_BY_CONDITIONS: &str = "ForgottenByConditions";
pub const PROPERTY_ORIGIN: &str = "property:";
pub const NULL: &str = "Null";
const MOST_ROUNDS: usize = 2;
pub(crate) const FAILURE: &str = "Temporal\\Exception\\Failure\\TemporalFailure";
type Continuation<'c, 'a> = &'c mut dyn FnMut(&mut Compiler<'a>) -> Result<String>;
type Parameters = HashMap<String, Type>;
type Creation = (Rc<Environment>, Vec<String>, String, Option<Rc<Frame>>);

pub struct Compiler<'a> {
    pub(crate) project: &'a Project,
    pub types: &'a Types<'a>,
    replay: bool,
    merged: bool,
    pub blocks: IndexMap<String, Block>,
    block_numbers: HashMap<String, usize>,
    pub routines: Vec<Routine>,
    pub counters: Vec<(String, &'static str)>,
    pub conditions: IndexMap<String, String>,
    pub results: IndexMap<String, Vec<Type>>,
    pub children: HashSet<String>,
    pub externals: HashSet<String>,
    pub throwables: IndexMap<String, String>,
    pub foreign_ids: Vec<At>,
    pub replay_errors: Vec<Error>,
    pub unnamed: BTreeSet<String>,
    pub found_operations: FoundOperations,
    pub assumed_calls: AssumedCalls,
    pub assumptions: Vec<String>,
    pub library_calls: Vec<LibraryCall>,
    pub result_sites: Vec<(At, String)>,
    pub backing_values: IndexMap<String, BackingValues>,
    pub versioned: bool,
    pub caught: IndexMap<String, String>,
    log_guards: HashSet<*const Expr>,
    literals: Vec<Literal>,
    yielded: *const Expr,
    pub scopes: bool,
    pub extras: IndexMap<&'static str, &'static str>,
    pub awaits: bool,
    pub handles_cancellation: bool,
    pub compensates: bool,
    in_cleanup: bool,
    pub cleanups: IndexMap<String, String>,
    pub positions: IndexMap<String, Vec<String>>,
    located: HashSet<(String, String)>,
    pub origins: IndexMap<String, Vec<String>>,
    variables: HashMap<String, Vec<String>>,
    main: Option<Rc<Function>>,
    pub(crate) workflow: String,
    continuations: usize,
    source: &'static str,
    shortened: Option<At>,
    pushed: bool,
    unset: Vec<(String, String, String)>,
    read: Vec<(String, String, At)>,
    block: Option<String>,
    catch: String,
    pub(crate) pure: bool,
    checked_conditions: Vec<*const Function>,
    loops: usize,
    carried: HashMap<(String, String), Place>,
    bound: usize,
    pub chooses: bool,
    sets_option: bool,
    pub(crate) guesses: Option<Vec<Guess>>,
    decides: bool,
    looping: bool,
    rounds: Option<Rounds>,
    spinning: bool,
    routine: usize,
    writes: Vec<Write>,
    answers: IndexMap<(usize, String), Answer>,
    unproven: Vec<(Option<String>, String)>,
    calls: Vec<Call>,
    leaks: bool,
    pub names_classes: bool,
    unknown_write: Option<At>,
    has_unknown_items: bool,
    pub bounded_loops: Vec<String>,
    library_call: Option<At>,
    pub callers: BTreeSet<String>,
    pub sites: Option<Sites>,
    registering: Vec<(*const Function, &'static str)>,
    query_sites: Vec<QuerySite>,
    pub questions: Questions,
    pub limits: IndexMap<String, Vec<Limits>>,
    kind_reads: Vec<String>,
    followed_inputs: HashSet<*const Expr>,
    exits: Vec<loop_exit::Exit>,
}

impl<'a> Compiler<'a> {
    pub fn new(project: &'a Project, types: &'a Types<'a>, replay: bool, merged: bool) -> Self {
        Self {
            project,
            types,
            replay,
            merged,
            blocks: IndexMap::new(),
            block_numbers: HashMap::new(),
            routines: vec![],
            conditions: IndexMap::new(),
            results: IndexMap::new(),
            children: HashSet::new(),
            externals: HashSet::new(),
            throwables: IndexMap::new(),
            foreign_ids: vec![],
            replay_errors: vec![],
            unnamed: BTreeSet::new(),
            found_operations: FoundOperations::default(),
            assumed_calls: AssumedCalls::default(),
            assumptions: vec![],
            library_calls: vec![],
            result_sites: vec![],
            backing_values: IndexMap::new(),
            versioned: false,
            caught: IndexMap::new(),
            log_guards: HashSet::new(),
            literals: vec![],
            yielded: std::ptr::null(),
            scopes: false,
            extras: IndexMap::new(),
            awaits: false,
            handles_cancellation: false,
            compensates: false,
            in_cleanup: false,
            cleanups: IndexMap::new(),
            positions: IndexMap::new(),
            located: HashSet::new(),
            origins: IndexMap::new(),
            variables: HashMap::new(),
            main: None,
            workflow: String::new(),
            continuations: 0,
            source: "",
            shortened: None,
            pushed: false,
            unset: vec![],
            read: vec![],
            block: None,
            catch: NO_CATCH.into(),
            pure: false,
            checked_conditions: vec![],
            loops: 0,
            carried: HashMap::new(),
            bound: 0,
            chooses: false,
            sets_option: false,
            guesses: None,
            decides: false,
            looping: false,
            rounds: None,
            spinning: false,
            routine: 0,
            writes: vec![],
            answers: IndexMap::new(),
            unproven: vec![],
            calls: vec![],
            leaks: false,
            names_classes: false,
            has_unknown_items: false,
            unknown_write: None,
            bounded_loops: vec![],
            counters: vec![],
            library_call: None,
            callers: BTreeSet::new(),
            sites: types.options.matcher_keys.then(Sites::default),
            registering: vec![],
            query_sites: vec![],
            questions: Questions::default(),
            limits: IndexMap::new(),
            kind_reads: vec![],
            followed_inputs: HashSet::new(),
            exits: vec![],
        }
    }

    pub(crate) fn add_field(&mut self, name: &'static str, initial: &'static str) {
        self.extras.insert(name, initial);
    }

    pub(crate) fn add_condition(&mut self, name: &str, condition: String) {
        self.conditions.insert(name.into(), condition);
    }

    pub(crate) fn allow_choices(&mut self) {
        self.chooses = true;
    }

    pub(crate) fn note_kind_read(&mut self, read: String) {
        self.kind_reads.push(read);
    }

    pub(crate) fn take_kind_reads(&mut self) -> Vec<String> {
        std::mem::take(&mut self.kind_reads)
    }
}

pub(crate) fn unsupported<T>(at: &At, reason: impl std::fmt::Display) -> Result<T> {
    Err(Error::at(at, format!("Unsupported {reason}")))
}

pub(crate) fn place(at: &At) -> String {
    format!("{}:{}", at.file.rsplit('/').next().unwrap_or_default(), at.line)
}

pub fn position_key(command: &str, name: &str) -> String {
    format!("{command} {name}")
}
