use crate::api;
use crate::api::failures::{self, Asked, Questions, Read};
use crate::api::limits::{Limits, Operation};
use crate::api::{exceptions, getters, retries};
use crate::ast::{
    Argument, Arm, At, Case, Cast, Catch, Class, ClassKind, Expr, Function, Hint, Item, Kind as StatementKind, Node, Operator, Parameter, Part, Shape,
    Statement,
};
use crate::class_names::SUBCLASSES_NAMED;
use crate::error::{Action, CANNOT_CHECK, Error, INSTALL, Nesting, Result, UNTYPED_RESULT};
use crate::format::Piece;
use crate::function_reference::refuses_count;
use crate::key_order;
use crate::misuse;
use crate::model::CANCELED_FAILURE;
use crate::null_read::not_null;
use crate::parser::REFERENCE_KEY;
use crate::prelude::{self, PRELUDE, PRELUDE_FILE, from_callable};
use crate::process_exit;
use crate::project::{Project, is_built_in_function, is_dynamic_start, is_php_data, short_name};
use crate::receiver::Member;
use crate::routine::{Block, Control, Frame, Link, Place, Routine, cell};
use crate::sites::{Site, Sites};
use crate::start::initializes;
use crate::tla;
use crate::type_tests::{TypeTest, type_test};
use crate::types::{
    ACTIVITY_PROXY, APPLICATION_FAILURE, CHILD_PROXY, CONTEXT_VALUES, ENCODED_VALUES, EXECUTION, Environment, INPUT_METHODS, Input, Kind, MIXED_CANCELLATION,
    Misbinding, NEXUS_FAILURE, NEXUS_HANDLE, NEXUS_PROXY, NUMBER, OperationId, PROMISE, REJECTED_VALUE, STANDARD_OBJECT, StubOptions, TIME_CLASSES, Type,
    Types, VALUES_INTERFACE, WORKFLOW, argument, bind, can_be_array, check_type, decodes_objects, has_object, holds_generator, is_described_function, is_mutex,
    is_null_test, is_read_once, is_relative, is_replaying, is_unknown_array, is_unpacked, item_callback, mismatch, of_value, single_return, sums_integers,
    variadic,
};
use crate::value::parse_value;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

mod failed_start;
mod misused;
mod recursion;
mod start;
mod versions;

type Subject<'a> = (&'a Expr, &'a Type, &'a dyn Fn(&str) -> String);

mod handler_home;
mod loop_exit;
mod whole_input;

use handler_home::{Home, Method, handler_environment, is_unbound};

const NO_CATCH: &str = "";
const TWO_GENERATOR_USES: &str = "generator that the workflow can use more than one time";
const BLOCK_MARK: char = '\u{1}';
const REFERENCE_ARGUMENT: &str =
    "parameter by reference that is not for a local variable in a call of a method of the same class through $this, self or static";
const VALIDATOR: &str = "validator";
const RESERVED: &str = "__temporal_";
pub const PHP_ERROR: &str = "PhpError";
const SAGA: &str = "Temporal\\Workflow\\Saga";
const GENERATOR_CLASSES: [&str; 3] = ["Generator", "Iterator", "Traversable"];
const PROMISE_INTERFACE: &str = "React\\Promise\\PromiseInterface";
const UNTYPED_ACTIVITY: &str = "Temporal\\Workflow\\ActivityStubInterface";
const UNTYPED_CHILD: &str = "Temporal\\Workflow\\ChildWorkflowStubInterface";
const SHARED: usize = usize::MAX;
const WORKFLOW_OBJECT: &str = "Object(1)";
pub const CONSTRUCTOR: &str = "__construct";
pub(crate) const OPAQUE: &str = "Opaque";
pub(crate) const FORGOTTEN_BY_CONDITIONS: &str = "ForgottenByConditions";
const TEXT_FUNCTIONS: [&str; 8] = ["sprintf", "trim", "strtolower", "strtoupper", "strlen", "mb_strlen", "str_contains", "str_starts_with"];
pub const PROPERTY_ORIGIN: &str = "property:";
pub const OPERATION_ORIGIN: &str = "operation:";
pub const RESULT_ORIGIN: &str = "result";
pub const NULL: &str = "Null";
const MOST_ROUNDS: usize = 2;
const CHANGING_FUNCTIONS: [&str; 5] = ["random_int", "usleep", "error_log", "array_shift", "array_pop"];
const UNINITIALIZED: &str = "Uninitialized";
const MARSHALLER: &str = "Temporal\\Internal\\Marshaller\\Meta\\";
const LENGTH_EXCEPTION: &str = "React\\Promise\\Exception\\LengthException";
const FAILURE: &str = "Temporal\\Exception\\Failure\\TemporalFailure";

const ACTIVITY_WAITS: i64 = 0;
const ACTIVITY_ABANDONS: i64 = 2;
const EXTERNAL_PROXY: &str = "Temporal\\Internal\\Workflow\\ExternalWorkflowProxy";
const UNTYPED_EXTERNAL: &str = "Temporal\\Workflow\\ExternalWorkflowStubInterface";
const UNTYPED_NEXUS: &str = "Temporal\\Workflow\\NexusServiceStubInterface";
const NEXUS_CANCELLATIONS: [&str; 5] = ["WaitCompleted", "Abandon", "TryCancel", "WaitRequested", "WaitCompleted"];
pub(crate) const CANCEL_EXTERNAL: &str = "CancelExternalWorkflow";
const CHILD_WAITS: i64 = 0;
const CHILD_TRIES: i64 = 2;
const RETURN_TYPE: Action = Action::Change("a declared return type");

type Continuation<'c, 'a> = &'c mut dyn FnMut(&mut Compiler<'a>) -> Result<String>;

enum Level {
    Pure(String, String),
    Choice(Place, String),
}

pub struct Compiler<'a> {
    pub(crate) project: &'a Project,
    pub types: &'a Types<'a>,
    replay: bool,
    pub blocks: IndexMap<String, Block>,
    block_numbers: HashMap<String, usize>,
    pub routines: Vec<Routine>,
    pub conditions: IndexMap<String, String>,
    pub results: IndexMap<String, Vec<Type>>,
    pub children: HashSet<String>,
    pub externals: HashSet<String>,
    pub throwables: IndexMap<String, String>,
    pub foreign_ids: Vec<At>,
    pub replay_errors: Vec<Error>,
    pub assumptions: Vec<String>,
    pub result_sites: Vec<(At, String)>,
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

pub(crate) struct Missing {
    pub(crate) give: String,
    pub(crate) site: Option<Site>,
}

struct Write {
    routine: usize,
    block: String,
    step: usize,
    target: Written,
}

enum Written {
    Slot(String),
    Property(String),
}

struct Answer {
    name: String,
    reads: Reads,
}

#[derive(Default)]
struct Reads {
    variables: Vec<String>,
    captured: Vec<String>,
    properties: Vec<String>,
    objects: bool,
}

pub(crate) struct Guess {
    key: Option<String>,
    text: String,
}

struct Question<'e> {
    text: String,
    parts: Vec<&'e Expr>,
    normal: Option<String>,
    lasts: bool,
}

struct Call {
    block: Option<String>,
    gets_known_object: bool,
}

#[derive(Clone)]
struct Rounds {
    count: Place,
    asked: Place,
}

struct Literal {
    function: Rc<Function>,
    captures: Vec<String>,
    entries: Vec<String>,
    creators: Vec<Option<Rc<Frame>>>,
}

type Parameters = HashMap<String, Type>;
type Creation = (Rc<Environment>, Vec<String>, String, Option<Rc<Frame>>);

struct Registered<'v> {
    kind: &'static str,
    name: &'v str,
    arguments: &'v [Value],
    is_dynamic: bool,
}

struct QuerySite {
    name: Option<String>,
    is_dynamic: bool,
    function: Rc<Function>,
    home: Home,
    captures: Vec<String>,
    creator: Option<Rc<Frame>>,
}

struct Initialization<'c> {
    class: &'c str,
    handler: &'c Rc<Function>,
    arguments: &'c [Value],
    constructs: bool,
    swallows: bool,
    wraps: bool,
}

enum Key<'e> {
    Late(&'e Expr),
    Early(&'e Expr, Place),
    Next,
}

enum Target<'e> {
    Plain(&'e Expr),
    Element(&'e Expr, Box<Target<'e>>, Key<'e>),
}

enum Field {
    Literal(String),
    Held(Place),
}

pub fn position_key(command: &str, name: &str) -> String {
    format!("{command} {name}")
}

pub(crate) fn falls_through(statements: &[Statement]) -> bool {
    statements.last().is_none_or(|statement| match &statement.kind {
        StatementKind::Return(_) => false,
        StatementKind::Expression(expression) => !matches!(expression.node, Node::Throw(_)),
        StatementKind::If { clauses, otherwise } => clauses.iter().any(|(_, body)| falls_through(body)) || falls_through(otherwise),
        StatementKind::For { conditions, body, .. } => !matches!(conditions.as_slice(), [] | [Expr { node: Node::Bool(true), .. }]) || breaks(body),
        StatementKind::Block(body) => falls_through(body),
        _ => true,
    })
}

fn breaks(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match &statement.kind {
        StatementKind::Break(_) => true,
        StatementKind::If { clauses, otherwise } => clauses.iter().any(|(_, body)| breaks(body)) || breaks(otherwise),
        StatementKind::For { body, .. } | StatementKind::Foreach { body, .. } | StatementKind::DoWhile { body, .. } | StatementKind::Block(body) => {
            breaks(body)
        }
        StatementKind::Try { body, catches, .. } => breaks(body) || catches.iter().any(|catch| breaks(&catch.body)),
        StatementKind::Switch { .. } => true,
        _ => false,
    })
}

fn is_effect(node: &Node) -> bool {
    match node {
        Node::Function { name, fallback, .. } => crate::lint::outside_effect(fallback.as_deref().unwrap_or(name)).is_some(),
        Node::Compound(..) | Node::Increment { .. } => true,
        _ => is_call(node),
    }
}

fn mentions_this(function: &Function) -> bool {
    function.body.iter().any(|statement| {
        statement.any(&mut |node| match node {
            Node::Variable(name) => name == "this",
            Node::Closure(inner) => mentions_this(inner),
            _ => false,
        })
    })
}

fn first_reads<'e>(expression: &'e Expr, reads: &mut Vec<&'e str>) {
    match &expression.node {
        Node::Property { owner, name, nullsafe: false } if matches!(&owner.node, Node::Variable(this) if this == "this") => reads.push(name),
        Node::Property { owner, nullsafe: false, .. } | Node::Not(owner) => first_reads(owner, reads),
        Node::Binary(operator, left, right) if !matches!(operator, Operator::And | Operator::Or | Operator::Coalesce) => {
            first_reads(left, reads);
            first_reads(right, reads);
        }
        _ => {}
    }
}

fn assigned_before(body: &[Statement], condition: &Rc<Function>, is_assigned: &dyn Fn(&Statement) -> bool, before: bool) -> Option<bool> {
    let mut assigned = before;
    for statement in body {
        if statement.any(&mut |node| matches!(node, Node::Closure(function) if Rc::ptr_eq(function, condition))) {
            return statement.bodies().into_iter().find_map(|inner| assigned_before(inner, condition, is_assigned, assigned)).or(Some(assigned));
        }
        assigned |= is_assigned(statement);
    }

    None
}

pub(crate) fn place(at: &At) -> String {
    format!("{}:{}", at.file.rsplit('/').next().unwrap_or_default(), at.line)
}

fn spins(conditions: &[Expr], body: &[Statement]) -> bool {
    matches!(conditions, [] | [Expr { node: Node::Bool(true), .. }])
        && body.iter().all(|statement| match &statement.kind {
            StatementKind::Block(inner) => spins(&[], inner),
            StatementKind::Continue(levels) => *levels == 1,
            _ => false,
        })
}

fn endless<T>(at: &At) -> Result<T> {
    let action = Action::Do("The workflow task does not end, because the condition is always true and the body does nothing");
    Err(Error::refused(at, "Unsupported loop that never ends", &action))
}

pub(crate) fn unsupported<T>(at: &At, reason: impl std::fmt::Display) -> Result<T> {
    Err(Error::at(at, format!("Unsupported {reason}")))
}

fn is_call(node: &Node) -> bool {
    matches!(
        node,
        Node::New { .. }
            | Node::Method { .. }
            | Node::MethodReference { .. }
            | Node::StaticMethod { .. }
            | Node::Function { .. }
            | Node::Invoke { .. }
            | Node::Yield(_)
            | Node::YieldFrom(_)
            | Node::Assign(..)
            | Node::Throw(_)
    )
}

fn has_return(statement: &Statement) -> bool {
    let mut found = false;
    statement.walk(&mut |inner| found |= matches!(inner.kind, StatementKind::Return(_)));
    found
}

pub(crate) fn is_write(node: &Node) -> bool {
    match node {
        Node::Compound(..) | Node::Increment { .. } | Node::Assign(..) => true,
        Node::Function { name, fallback, .. } => {
            let name = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
            ["array_shift", "array_pop"].contains(&name.as_str())
        }
        _ => false,
    }
}

fn referenced(argument: &Expr) -> Option<&str> {
    match &argument.node {
        Node::Assign(_, value) if let Node::Reference { variable, .. } = &value.node => target_variable(variable),
        _ => None,
    }
}

fn marks(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut position = 0;

    text.split(BLOCK_MARK).enumerate().filter_map(move |(index, part)| {
        let start = position;
        position += part.len() + BLOCK_MARK.len_utf8();
        (index % 2 == 1).then(|| (start - BLOCK_MARK.len_utf8(), part))
    })
}

fn unmarked(text: &str) -> String {
    text.split(BLOCK_MARK).step_by(2).collect()
}

fn is_name(symbol: char) -> bool {
    symbol.is_ascii_alphanumeric() || symbol == '_'
}

fn path_length(text: &str) -> usize {
    let brackets = groups(text);
    let mut length = 0;
    while let Some(symbol) = text[length..].chars().next() {
        length = match symbol {
            '.' => text[length + 1..].find(|symbol| !is_name(symbol)).map_or(text.len(), |end| length + 1 + end),
            '[' => brackets.iter().find(|(start, _)| *start == length).map_or(text.len(), |(_, end)| *end),
            _ => break,
        };
    }

    length
}

fn groups(text: &str) -> Vec<(usize, usize)> {
    let mut groups = vec![];
    let mut open = vec![];
    let (mut is_text, mut is_escaped) = (false, false);
    let mut skipped = 0;
    for (position, symbol) in text.char_indices() {
        let is_pair = position >= skipped && text[position..].starts_with(if symbol == '<' { "<<" } else { ">>" });
        match symbol {
            _ if is_escaped => is_escaped = false,
            '\\' if is_text => is_escaped = true,
            '"' => is_text = !is_text,
            _ if is_text => {}
            '(' => open.push(text[..position].trim_end_matches(is_name).len()),
            '[' | '{' => open.push(position),
            '<' if is_pair => {
                skipped = position + 2;
                open.push(position);
            }
            ')' | ']' | '}' => groups.extend(open.pop().map(|start| (start, position + 1))),
            '>' if is_pair => {
                skipped = position + 2;
                groups.extend(open.pop().map(|start| (start, position + 2)));
            }
            _ => {}
        }
    }

    groups
}

fn is_in_try(value: &Expr, function: &Function) -> bool {
    let mut found = false;
    for statement in &function.body {
        statement.walk(&mut |part| {
            found |= matches!(part.kind, StatementKind::Try { .. }) && part.any(&mut |node| std::ptr::eq(node, &value.node));
        });
    }

    found
}

fn target_variable(target: &Expr) -> Option<&str> {
    match &target.node {
        Node::Variable(name) => Some(name),
        Node::Property { owner, .. } => target_variable(owner),
        Node::Index { array, .. } => target_variable(array),
        _ => None,
    }
}

fn received(kind: &'static str, handler: &Function, arguments: &[Value]) -> Input {
    let needed = handler.parameters.iter().filter(|parameter| parameter.default.is_none() && !parameter.variadic).count();

    Input { kind, values: (arguments.len() >= needed).then(|| Rc::new(arguments.to_vec())) }
}

fn is_time(kind: &Type) -> bool {
    kind.kind == Kind::Opaque && kind.class.as_deref() == Some("DateTimeInterface")
}

fn is_literal(expression: &Expr) -> bool {
    matches!(expression.node, Node::Null | Node::Bool(_) | Node::Int(_) | Node::String(_))
}

fn variables(function: &Function) -> Vec<String> {
    fn add(names: &mut Vec<String>, name: &str) {
        if name != "this" && !names.iter().any(|other| other == name) {
            names.push(name.into());
        }
    }

    let mut names = vec![];
    for statement in &function.body {
        for expression in statement.expressions() {
            expression.walk(&mut |expression| match &expression.node {
                Node::Variable(name) => add(&mut names, name),
                Node::Closure(inner) if inner.shape == Shape::Arrow => variables(inner).iter().for_each(|name| add(&mut names, name)),
                Node::Closure(inner) => inner.uses.iter().for_each(|item| add(&mut names, &item.name)),
                _ => {}
            });
        }
    }
    names.retain(|name| function.parameters.iter().all(|parameter| parameter.name != *name));

    names
}

impl<'a> Compiler<'a> {
    pub fn new(project: &'a Project, types: &'a Types<'a>, replay: bool) -> Self {
        Self {
            project,
            types,
            replay,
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
            assumptions: vec![],
            result_sites: vec![],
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

    pub fn workflow(&mut self, class: &str, handler: &str, arguments: &[Value]) -> Result<String> {
        let method = self.project.start_method(class)?.ok_or_else(|| missing_method(class, handler))?;
        self.main = Some(method.clone());
        self.workflow = class.into();
        self.callers.insert(class.into());
        let environment = self.entry_environment(class, &method, arguments)?;
        let input = match self.gets_input(&method) {
            true => Input { kind: "workflow", values: self.start_values(arguments) },
            false => received("workflow", &method, arguments),
        };
        environment.input.replace(Some(Rc::new(input)));
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: true, swallows: false, wraps: true };
        let routine = self.routine(environment, None, true, false, Some(&initialization))?;

        Ok(format!("{routine}({})", self.entry_arguments(&scope, &method, arguments)?))
    }

    pub fn handler(&mut self, class: &str, name: &str, arguments: &[Value], kind: &'static str) -> Result<String> {
        let method = self.entry_method(class, name)?;
        let environment = self.entry_environment(class, &method, arguments)?;
        environment.input.replace(Some(Rc::new(received(kind, &method, arguments))));
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: false, swallows: kind != VALIDATOR, wraps: true };
        let routine = self.routine(environment, None, true, false, Some(&initialization))?;

        Ok(format!("{routine}({})", self.entry_arguments(&scope, &method, arguments)?))
    }

    pub fn validator(&mut self, class: &str, name: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, name)?;
        for parameter in &method.parameters {
            if self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object {
                return unsupported(&parameter.at, "object argument of an update validator");
            }
        }

        self.handler(class, name, arguments, VALIDATOR)
    }

    pub fn query(&mut self, class: &str, name: &str, method: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, method)?;
        for parameter in &method.parameters {
            if self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object {
                return unsupported(&parameter.at, "object argument of a query");
            }
        }
        let environment = self.entry_environment(class, &method, arguments)?;
        environment.input.replace(Some(Rc::new(received("query", &method, arguments))));
        let frame = Frame::new(environment.clone(), 0, Link::None, None);
        let parameters = method.parameters.iter().map(|parameter| parameter.name.clone());
        frame.bindings.borrow_mut().extend(parameters.zip(self.entry_values(&environment.scope, &method, arguments)?));

        self.query_value(name, frame)
    }

    fn query_value(&mut self, name: &str, frame: Frame) -> Result<String> {
        let environment = frame.environment.clone();
        let method = environment.function.clone();
        let outer = (self.block.take(), std::mem::replace(&mut self.pure, true), self.guesses.replace(vec![]));
        let value = self.pure_body(&method.body, &[], &Rc::new(frame));
        let guesses = self.guesses.take().unwrap_or_default();
        (self.block, self.pure, self.guesses) = outer;
        let value = value.map_err(|error| match error {
            Error::Unsupported { reason, file, line, action } if reason == "Unsupported effect in a condition" => {
                let reason = format!("The query {name} has an effect, for example a command, a yield or a write to a property");
                Error::Unsupported { reason, file, line, action }
            }
            other => other,
        })?;
        let kind = self.types.returned(&environment)?;
        let hidden = self.types.hidden_object.get();
        let shown = self.export(value, &kind, &method.at);
        self.types.hidden_object.set(hidden);

        shown.map(|value| agreed("Agreed", value, guesses.len(), &tla::sequence(guesses.iter().map(|_| "BOOLEAN".into()))))
    }

    pub fn check_arrays(&self) -> Result<()> {
        match &self.shortened {
            Some(at) if self.pushed => unsupported(at, "unset of an array element in a workflow that also adds array values without a key"),
            _ => Ok(()),
        }
    }

    fn constant(&self, expression: &Expr, scope: &str) -> Result<String> {
        let value = self.project.evaluate(expression, scope)?;
        if tla::outside_the_model(&value).is_some() {
            return Err(outside_the_range(&expression.at));
        }

        Ok(tla::literal(&value))
    }

    pub fn fields(&mut self, class: &str) -> Result<Vec<(String, String)>> {
        let mut fields = vec![];
        for property in self.project.properties(class)? {
            if property.is_hooked || !self.types.property(class, &property.name)?.is_static() {
                let value = match (&property.default, &property.hint) {
                    (Some(default), _) => self.default_value(&property, default)?,
                    (None, Some(_)) if !property.is_hooked => UNINITIALIZED.into(),
                    _ => NULL.into(),
                };
                fields.push((property.name, value));
            }
        }

        Ok(fields)
    }

    fn default_value(&mut self, property: &crate::ast::Property, default: &Expr) -> Result<String> {
        if self.types.is_unknown_constant(default, &property.scope) {
            self.assume_unknown(&format!("the default value of the property {}::${}", property.scope, property.name), &default.at);
            return Ok(OPAQUE.into());
        }

        self.constant(default, &property.scope)
    }

    fn entry_method(&self, class: &str, name: &str) -> Result<Rc<Function>> {
        self.project.method(class, name)?.ok_or_else(|| missing_method(class, name))
    }

    fn entry_environment(&self, class: &str, method: &Rc<Function>, arguments: &[Value]) -> Result<Rc<Environment>> {
        let parameters = self.entry_parameters(method, arguments)?;

        Ok(Environment::new(class, self.project.scope(class, method)?, method.clone(), parameters, None))
    }

    fn start_values(&self, arguments: &[Value]) -> Option<Rc<Vec<Value>>> {
        (!self.types.options.arguments_omitted).then(|| Rc::new(arguments.to_vec()))
    }

    fn gets_input(&self, method: &Function) -> bool {
        is_dynamic_start(method) || method.name == CONSTRUCTOR && self.main.as_ref().is_some_and(|main| is_dynamic_start(main))
    }

    fn entry_parameters(&self, method: &Function, arguments: &[Value]) -> Result<HashMap<String, Type>> {
        if self.gets_input(method) {
            let input = Type::input(self.start_values(arguments));
            return Ok(method.parameters.iter().map(|parameter| (parameter.name.clone(), input.clone())).collect());
        }
        let mut parameters = HashMap::new();
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            if declared.is_input() {
                return unsupported(&parameter.at, "parameter that takes all values in a handler that is not dynamic");
            }
            if declared.is(&[Kind::Object, Kind::Enum]) && parameter.variadic {
                return unsupported(&parameter.at, "object argument of a handler");
            }
            let given = if parameter.variadic { arguments.get(position..).unwrap_or_default() } else { arguments.get(position..=position).unwrap_or_default() };
            if given.iter().any(has_object) && decodes_objects(parameter.hint.as_ref(), &declared) {
                let reason = format!("Unsupported argument ${} that the SDK gives as an object of the class stdClass", parameter.name);
                return Err(Error::refused(&parameter.at, reason, &Action::Do("Declare the parameter type array, so that the SDK gives an array")));
            }
            if given.iter().any(Value::is_f64) && declared.kind != Kind::Mixed {
                return Err(Error::at(&parameter.at, format!("The type {} does not accept the type float", declared.kind)));
            }
            if parameter.variadic {
                for (index, value) in given.iter().enumerate() {
                    if let Some(reason) = mismatch(&declared, &of_value(value)) {
                        return Err(Error::at(&parameter.at, format!("{reason} at position {} of the arguments", position + index + 1)));
                    }
                }
                parameters.insert(parameter.name.clone(), variadic(declared, given.iter().map(of_value).collect()));
                continue;
            }
            if let Some(value) = arguments.get(position).filter(|_| !declared.is(&[Kind::Object, Kind::Enum])) {
                check_type(&declared, &of_value(value), &parameter.at)?;
            }
            if arguments.get(position).is_none() && self.default_of(parameter).is_none() {
                parameters.insert(parameter.name.clone(), Type::unknown(&declared).decoded());
                continue;
            }
            let value = arguments.get(position).filter(|value| declared.is(&[Kind::Mixed, Kind::Array]) && declared.class.is_none() || value.is_f64());
            parameters.insert(parameter.name.clone(), value.map_or(declared, of_value));
        }

        Ok(parameters)
    }

    fn default_of<'b>(&self, parameter: &'b Parameter) -> Option<&'b Expr> {
        parameter.default.as_ref().filter(|_| self.types.takes_defaults())
    }

    fn entry_arguments(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<String> {
        let values = ["0".to_string()].into_iter().chain(self.entry_values(scope, method, arguments)?);

        Ok(values.collect::<Vec<_>>().join(", "))
    }

    fn entry_values(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<Vec<String>> {
        if self.gets_input(method) {
            return Ok(method.parameters.iter().map(|_| OPAQUE.into()).collect());
        }
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            result.push(match (arguments.get(position), self.default_of(parameter)) {
                _ if parameter.variadic => tla::literal(&arguments[position.min(arguments.len())..].to_vec().into()),
                (Some(Value::Null), _) if declared.nullable => NULL.into(),
                (Some(value), _) if declared.kind == Kind::Enum => {
                    let class = declared.class.as_deref().unwrap_or_default();
                    let name = value.get("name").filter(|name| name.is_string());
                    match self.project.cases(class)?.into_iter().find(|case| name.is_some_and(|name| case.get("name") == Some(name))) {
                        Some(case) => tla::literal(&case),
                        None => {
                            let reason = format!(
                                "The JSON converter of the SDK accepts only {{\"name\": <case>}} with a case of {class} for the argument ${}. The workflow fails with the JSON value {value}",
                                parameter.name
                            );
                            let shape = format!("\"arguments\" with {{\"name\": \"<case>\"}} for ${}", parameter.name);
                            return Err(Error::refused(&parameter.at, reason, &Action::Give(&shape)));
                        }
                    }
                }
                (Some(value), _) => {
                    if declared.kind != Kind::Object && tla::without_floats(value) != *value {
                        self.assume_unknown(&format!("the float in the argument ${}", parameter.name), &parameter.at);
                    }
                    tla::literal(value)
                }
                (None, Some(Expr { node: Node::New { .. }, .. })) if declared.kind == Kind::Object => NULL.into(),
                (None, Some(default)) => self.constant(default, scope)?,
                (None, None) => {
                    self.assume(format!(
                        "The tool has no value for the argument ${} of {scope}::{}() in {}. It takes the argument as a value that the model does not know.",
                        parameter.name,
                        method.name,
                        place(&parameter.at)
                    ));
                    OPAQUE.into()
                }
            });
        }

        Ok(result)
    }

    fn routine(
        &mut self,
        environment: Rc<Environment>,
        creator: Option<&Rc<Frame>>,
        exports: bool,
        binds_this: bool,
        initialization: Option<&Initialization>,
    ) -> Result<String> {
        let function = environment.function.clone();
        let outer = (self.block.take(), std::mem::take(&mut self.catch), std::mem::take(&mut self.pure), std::mem::take(&mut self.loops));

        let entry = self.block_at(&environment, &function.at);
        let index = self.routines.len();
        let context = (std::mem::replace(&mut self.routine, index), std::mem::take(&mut self.looping), std::mem::take(&mut self.spinning));
        self.routines.push(Routine::new(entry.clone()));
        self.block = Some(entry.clone());
        let link = if creator.is_some() { Link::Creator } else { Link::None };
        let frame = Rc::new(Frame { exports, ..Frame::new(environment, index, link, creator.cloned()) });

        let mut names = if binds_this { vec!["this".to_string()] } else { vec![] };
        names.extend(self.captures(&function, creator)?);
        names.extend(function.parameters.iter().map(|parameter| parameter.name.clone()));
        for (position, name) in names.into_iter().enumerate() {
            let slot = self.routines[index].slot(&name, Some(format!("p{}", position + 1)));
            let is_cell = function.refers(&name);
            frame.slots.borrow_mut().insert(name, Place { is_cell, ..Place::new(slot) });
        }
        self.share_variables(&frame, &function.at)?;

        let mut runs = true;
        if let Some(initialization) = initialization {
            self.hydrate_arguments(initialization, &frame)?;
            if initialization.constructs {
                runs = self.initialize(initialization, &frame)?;
                let main = self.next(&frame, &function.at);
                self.finish("main", vec![("next", tla::string(&main))], &[&main], &main, &function.at)?;
            }
        }
        let dispatch = initialization.filter(|_| !function.is_generator()).map(|initialization| (self.next(&frame, &function.at), initialization));
        if let Some((root, _)) = &dispatch {
            self.catch = root.clone();
        }
        if runs {
            self.body(&frame, &function.at)?;
        }
        if let Some((root, initialization)) = dispatch {
            self.dispatch_error(root, initialization, &frame, &function.at)?;
        }
        (self.block, self.catch, self.pure, self.loops) = outer;
        (self.routine, self.looping, self.spinning) = context;

        Ok(format!("New_{entry}"))
    }

    fn body(&mut self, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let function = frame.environment.function.clone();
        self.statements(&function.body, frame)?;
        if function.shape != Shape::Arrow {
            self.leave(None, falls_through(&function.body), frame, at)?;
        }

        Ok(())
    }

    fn dispatch_error(&mut self, root: String, initialization: &Initialization, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let swallows = initialization.swallows;
        self.block = Some(root);
        self.catch = NO_CATCH.into();
        let mut sets = if initialization.wraps { vec![self.subclasses("TypeError")] } else { vec![] };
        if swallows {
            sets.push(self.subclasses(misuse::INVALID_ARGUMENT));
        }
        let (caught, other) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{}.class \\in ({})", self.error(), sets.join(" \\cup ")), &caught, &other, &caught, at)?;
        let error = self.error();
        self.step(&format!("[{} EXCEPT !.phpError = IF @ = Null /\\ {error}.class \\in PhpErrors THEN {error} ELSE @]", self.state()), at)?;
        if swallows {
            self.finish_return(NULL.into(), false, frame, at)?;
        } else {
            let wrapped = format!("Throwable({}, {error}.message, {error})", tla::string(short_name(misuse::INVALID_ARGUMENT)));
            self.throw(wrapped, frame, at)?;
        }
        self.block = Some(other);

        self.throw(self.error(), frame, at)
    }

    fn initialize(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<bool> {
        let Some(constructor) = self.project.method(initialization.class, CONSTRUCTOR)? else {
            return Ok(true);
        };
        let mut values = vec![];
        let gets_arguments = initializes(&constructor);
        let environment = if gets_arguments {
            let environment = self.entry_environment(initialization.class, &constructor, initialization.arguments)?;
            environment.input.replace(frame.environment.input.borrow().clone());
            environment
        } else {
            self.types.call(initialization.class, &constructor, &[], &frame.environment)?
        };
        if gets_arguments {
            for (parameter, given) in constructor.parameters.iter().zip(&initialization.handler.parameters) {
                values.push((parameter.name.clone(), self.read(&given.name, frame, &given.at)?));
            }
            let handler = self.entry_method(initialization.class, &initialization.handler.name)?;
            if self.rejects_untyped_object(&handler, &constructor, frame)? {
                return Ok(false);
            }
        }
        self.inline(environment, &values, None, frame, &initialization.handler.at, Link::Call)?;

        Ok(true)
    }

    fn hydrate_arguments(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<()> {
        for (position, parameter) in initialization.handler.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            let given = initialization.arguments.get(position);
            if let (None, Some(default @ Expr { node: Node::New { .. }, .. }), Kind::Object) = (given, &parameter.default, declared.kind) {
                let value = self.expression(default, frame)?;
                self.write(&parameter.name, value, frame, &default.at)?;
                continue;
            }
            let (Some(class), Some(value)) = (declared.class.as_ref().filter(|_| declared.kind == Kind::Object), given) else {
                continue;
            };
            if value.is_null() && declared.nullable {
                continue;
            }
            let Some(place) = self.place(&parameter.name, frame) else {
                continue;
            };
            self.source = if initialization.constructs { "\"arguments\"" } else { "\"signals\" or \"updates\"" };
            self.hydrate(class, value, &format!("argument ${}", parameter.name), &place, &parameter.at, frame)?;
        }

        Ok(())
    }

    fn hydrate(&mut self, class: &str, value: &Value, owner: &str, id: &Place, at: &At, frame: &Rc<Frame>) -> Result<String> {
        let option = self.source;
        let empty = serde_json::Map::new();
        let object = match value {
            Value::Object(object) => object,
            Value::Array(items) if items.is_empty() => &empty,
            _ => {
                let shape = format!("{option} with a JSON object for the {owner}");
                return Err(Error::refused(at, format!("The JSON value of the {owner} is not an object of the class {class}"), &Action::Give(&shape)));
            }
        };
        let lineage = self.project.lineage(class)?;
        let properties = self.project.properties(class)?;
        let is_marshalled = |attributes: &[crate::ast::Attribute]| attributes.iter().any(|attribute| attribute.name.starts_with(MARSHALLER));
        if lineage.iter().any(|class| is_marshalled(&class.attributes)) || properties.iter().any(|property| is_marshalled(&property.attributes)) {
            return unsupported(at, format_args!("marshalling attribute of the class {class}"));
        }
        let mut fields = vec![];
        for property in properties {
            if self.types.property(class, &property.name)?.is_static() {
                continue;
            }
            let name = &property.name;
            let field = match (object.get(name).filter(|_| property.is_public), &property.default) {
                (Some(given), _) => self.fit(class, &property, property.hint.as_ref(), given, at, frame)?,
                (None, Some(default)) => Field::Literal(self.default_value(&property, default)?),
                (None, None) if property.hint.is_none() => Field::Literal(NULL.into()),
                (None, None) => {
                    let shape = format!("{option} with the property {name} in the JSON object of the {owner}, for example {{\"{name}\": <value>}}");
                    if let Some((_, _, read)) = self.read.iter().find(|(other, field, _)| field == name && self.related(other, class)) {
                        let reason = format!("Unsupported read of the property {class}::${name} that the JSON value of the {owner} does not set");
                        return Err(Error::refused(read, reason, &Action::Give(&shape)));
                    }
                    self.unset.push((class.into(), name.clone(), shape));
                    Field::Literal(NULL.into())
                }
            };
            fields.push((property.name, field));
        }
        let fields: Vec<_> = fields
            .into_iter()
            .map(|(name, field)| {
                let value = self.held(&field);
                (name, value)
            })
            .collect();
        self.call_into("new", vec![("fields", tla::fields(&fields))], id, frame, at)
    }

    fn fit(&mut self, class: &str, property: &crate::ast::Property, hint: Option<&Hint>, value: &Value, at: &At, frame: &Rc<Frame>) -> Result<Field> {
        let name = &property.name;
        let shape = format!("{} with a value of the type of {class}::${name}", self.source);
        let refused = || Err(Error::refused(at, format!("The property {class}::${name} does not accept the JSON value {value}"), &Action::Give(&shape)));
        let literal = Field::Literal(tla::literal(value));
        let is_float = match hint {
            Some(Hint::Name(kind)) if kind == "float" => value.is_number(),
            Some(Hint::Name(kind)) => kind == "mixed" && value.is_f64(),
            other => other.is_none() && value.is_f64(),
        };
        if is_float {
            self.assume_unknown(&format!("the float in the property {class}::${name}"), at);
            self.types.learn_property(property, Type::opaque("float"))?;
            return Ok(Field::Literal(OPAQUE.into()));
        }
        let fits = match (hint, value) {
            (None, _) => check_type(&self.types.property(class, name)?, &of_value(value), at).is_ok(),
            (Some(Hint::Name(kind)), _) if kind == "mixed" => check_type(&self.types.property(class, name)?, &of_value(value), at).is_ok(),
            (Some(Hint::Nullable(_)), Value::Null) => true,
            (Some(Hint::Nullable(inner)), _) => return self.fit(class, property, Some(inner), value, at, frame),
            (Some(Hint::Name(kind)), _) => match kind.as_str() {
                "int" => value.is_i64(),
                "string" => value.is_string(),
                "bool" => value.is_boolean(),
                "true" => value == &Value::Bool(true),
                "false" => value == &Value::Bool(false),
                "array" if value.is_null() => return Ok(Field::Literal(tla::sequence([]))),
                "array" => value.is_array() || value.is_object(),
                _ => match self.project.find(kind)? {
                    Some(enumeration) if enumeration.kind == ClassKind::Enum => {
                        let scalar = value.is_string() || value.is_i64();
                        return match self
                            .case(kind, value)?
                            .or_else(|| scalar.then(|| self.project.cases(kind).ok()?.into_iter().find(|case| case.get("value") == Some(value))).flatten())
                        {
                            Some(case) => Ok(Field::Literal(tla::literal(&case))),
                            None => refused(),
                        };
                    }
                    Some(nested) if nested.kind == ClassKind::Class && self.types.named(kind)?.kind == Kind::Object => {
                        let nested = if value.is_null() { Value::Object(serde_json::Map::new()) } else { value.clone() };
                        let place = self.slot(frame, "object");
                        self.hydrate(kind, &nested, &format!("property {class}::${name}"), &place, at, frame)?;
                        return Ok(Field::Held(place));
                    }
                    _ => return unsupported(at, format_args!("property {class}::${name} of the type {kind} in an argument")),
                },
            },
            (Some(Hint::Union(members)), _) => {
                let mut fitting = 0;
                for member in members {
                    fitting += usize::from(match member {
                        Hint::Name(kind) if kind == "int" => value.is_i64(),
                        Hint::Name(kind) if kind == "string" => value.is_string(),
                        Hint::Name(kind) if kind == "bool" => value.is_boolean(),
                        Hint::Name(kind) if kind == "array" => value.is_array() || value.is_object(),
                        _ => return unsupported(at, format_args!("property {class}::${name} of a union type in an argument")),
                    });
                }
                fitting == 1
            }
            (Some(Hint::Object | Hint::Other | Hint::Generic(..) | Hint::Shape(_)), _) => {
                return unsupported(at, format_args!("property {class}::${name} of a union type in an argument"));
            }
        };

        if fits && tla::without_floats(value) != *value {
            return unsupported(at, format_args!("float in the array of the property {class}::${name}"));
        }
        if !fits {
            return refused();
        }
        if self.types.declared(property.hint.as_ref())?.kind == Kind::Array {
            self.types.learn_elements(property, of_value(value));
        }

        Ok(literal)
    }

    fn case(&self, class: &str, value: &Value) -> Result<Option<Value>> {
        let Value::Object(fields) = value else {
            return Ok(None);
        };
        let matches = |case: &Value| match fields.get("value") {
            Some(given) if given.is_string() || given.is_i64() => case.get("value") == Some(given),
            _ => fields.get("name").is_some_and(Value::is_string) && case.get("name") == fields.get("name"),
        };
        Ok(self.project.cases(class)?.into_iter().find(matches))
    }

    fn related(&self, first: &str, second: &str) -> bool {
        self.project.is_a(first, second).unwrap_or(true) || self.project.is_a(second, first).unwrap_or(true)
    }

    fn captures(&self, function: &Function, creator: Option<&Rc<Frame>>) -> Result<Vec<String>> {
        let Some(creator) = creator else {
            return Ok(vec![]);
        };
        let mut names = match function.shape {
            Shape::Arrow => variables(function).into_iter().filter(|name| self.is_defined(name, creator)).collect(),
            _ => function.uses.iter().map(|item| item.name.clone()).collect::<Vec<_>>(),
        };
        if self.is_defined("this", creator) {
            names.push("this".into());
        }

        let mut result = vec![];
        for name in names {
            if !self.types.variable(&name, &creator.environment)?.is_static() {
                result.push(name);
            }
        }

        Ok(result)
    }

    fn is_defined(&self, name: &str, frame: &Rc<Frame>) -> bool {
        Self::binding(name, frame).is_some() || self.place(name, frame).is_some()
    }

    fn closure(&mut self, function: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut values = vec!["c".to_string()];
        let captures = self.captures(function, Some(frame))?;
        for name in &captures {
            values.push(self.captured(name, function, frame, at)?);
        }
        values.extend(self.defaults(function, &frame.environment.scope)?);
        let routine = self.routine(frame.environment.child(function), Some(frame), false, false, None)?;
        self.remember(function, captures, &routine, Some(frame));

        Ok(format!("{routine}({})", values.join(", ")))
    }

    fn defaults(&self, function: &Function, class: &str) -> Result<Vec<String>> {
        let defaults = function.parameters.iter().map(|parameter| match &parameter.default {
            Some(default) => self.constant(default, class),
            None => Ok(NULL.into()),
        });

        defaults.collect()
    }

    fn label(&self, environment: &Environment, at: &At) -> String {
        let mut environment = environment;
        while environment.function.shape != Shape::Method
            && let Some(parent) = &environment.parent
        {
            environment = parent;
        }
        let name = environment.function.name.as_str();

        format!("{}_{}", if name == CONSTRUCTOR { "construct".into() } else { tla::identifier(name) }, at.line)
    }

    fn block_at(&mut self, environment: &Environment, at: &At) -> String {
        let label = self.label(environment, at);
        let mut name = label.clone();
        let number = self.block_numbers.entry(label.clone()).or_insert(2);
        while self.blocks.contains_key(&name) {
            name = format!("{label}_{number}");
            *number += 1;
        }
        self.blocks.insert(name.clone(), Block::new(name.clone()));

        name
    }

    pub(crate) fn next(&mut self, frame: &Frame, at: &At) -> String {
        self.block_at(&frame.environment, at)
    }

    pub(crate) fn state(&self) -> String {
        self.block.as_ref().map_or_else(|| "s".into(), |name| format!("{}{BLOCK_MARK}{name}{BLOCK_MARK}", self.blocks[name].state))
    }

    fn local(&mut self, text: &str, at: &At) -> Result<String> {
        let current = self.block.clone().unwrap_or_default();

        self.text_in(&current, text, at)
    }

    fn text_in(&mut self, target: &str, text: &str, at: &At) -> Result<String> {
        let Some((position, block)) = marks(text).find(|(_, block)| *block != target) else {
            return Ok(unmarked(text));
        };
        let start = text[..position].rfind('s').unwrap_or_default();
        let is_old_value = |(from, to): &(usize, usize)| {
            let is_index = text[*from..].starts_with('[') && text[..*from].ends_with(|symbol| is_name(symbol) || symbol == ']' || symbol == ')');
            *from <= start && position < *to && !is_index && !text[*from..*to].contains('@') && marks(&text[*from..*to]).all(|(_, other)| other == block)
        };
        let path = position + block.len() + 2 * BLOCK_MARK.len_utf8();
        let (from, to) = groups(text).into_iter().filter(is_old_value).min().unwrap_or((start, path + path_length(&text[path..])));
        if to == path {
            return unsupported(at, "value that the model reads after a step that can change it");
        }
        let value = self.text_in(block, &text[from..to], at)?;
        let place = self.carry(block, value, at)?;
        let following = self.text_in(target, &text[to..], at)?;

        Ok(format!("{}{}{following}", unmarked(&text[..from]), place.held(&self.blocks[target].state)))
    }

    fn carry(&mut self, block: &str, value: String, at: &At) -> Result<Place> {
        let key = (block.to_string(), value);
        if let Some(place) = self.carried.get(&key) {
            return Ok(place.clone());
        }
        if self.blocks[block].exit.is_empty() {
            return unsupported(at, "value that the model reads after a step that can change it");
        }
        let place = Place::new(self.routines[self.routine].slot("held", None));
        let block = &mut self.blocks[block];
        block.append(&place.write(&block.state, &key.1));
        self.carried.insert(key, place.clone());

        Ok(place)
    }

    fn writable(&mut self, at: &At) -> Result<&mut Block> {
        match &self.block {
            Some(name) if !self.pure => Ok(&mut self.blocks[name]),
            _ => unsupported(at, "effect in a condition"),
        }
    }

    pub(crate) fn step(&mut self, expression: &str, at: &At) -> Result<()> {
        self.writable(at)?;
        let expression = self.local(expression, at)?;
        let block = self.writable(at)?;
        let name = format!("s{}", block.steps.len() + 1);
        block.steps.push(format!("{name} == {expression}"));
        block.state = name;

        Ok(())
    }

    pub(crate) fn store(&mut self, place: &Place, value: &str, at: &At) -> Result<()> {
        self.step(&place.write(&self.state(), value), at)?;
        if place.is_own() {
            self.record_write(Written::Slot(place.slot.clone()));
        }

        Ok(())
    }

    fn store_property(&mut self, owner: &str, name: &str, value: &str, at: &At) -> Result<()> {
        self.step(&format!("[{} EXCEPT !.heap[{owner}.object].{} = {value}]", self.state(), tla::identifier(name)), at)?;
        self.record_write(Written::Property(name.into()));

        Ok(())
    }

    fn record_write(&mut self, target: Written) {
        if let Some(block) = self.block.clone() {
            let step = self.blocks[&block].steps.len() - 1;
            self.writes.push(Write { routine: self.routine, block, step, target });
        }
    }

    pub(crate) fn load(&self, place: &Place) -> String {
        place.read(&self.state())
    }

    pub(crate) fn slot(&mut self, frame: &Frame, name: &str) -> Place {
        Place::new(self.routines[frame.routine].slot(name, None))
    }

    fn finish(&mut self, kind: &str, fields: Vec<(&'static str, String)>, targets: &[&str], next: &str, at: &At) -> Result<()> {
        self.writable(at)?;
        let fields = fields.into_iter().map(|(name, value)| Ok((name, self.local(&value, at)?))).collect::<Result<Vec<_>>>()?;
        let block = self.writable(at)?;
        block.exit = vec![("do", tla::string(kind)), ("state", block.state.clone())];
        block.exit.extend(fields);
        block.targets = targets.iter().filter(|target| **target != NO_CATCH).map(ToString::to_string).collect();
        self.block = Some(next.into());

        Ok(())
    }

    pub(crate) fn jump(&mut self, target: &str, next: &str, at: &At) -> Result<()> {
        self.finish("jump", vec![("next", tla::string(target))], &[target], next, at)
    }

    pub(crate) fn branch(&mut self, condition: &str, then: &str, otherwise: &str, next: &str, at: &At) -> Result<()> {
        let target = format!("IF {condition} THEN {} ELSE {}", tla::string(then), tla::string(otherwise));

        self.finish("jump", vec![("next", target)], &[then, otherwise], next, at)
    }

    pub(crate) fn throw(&mut self, error: String, frame: &Frame, at: &At) -> Result<()> {
        let next = self.next(frame, at);
        let catch = self.catch.clone();

        self.finish("throw", vec![("value", error), ("catch", tla::string(&catch))], &[&catch], &next, at)
    }

    pub(crate) fn call(&mut self, name: &str, operation: Vec<(&'static str, String)>, frame: &Frame, at: &At) -> Result<String> {
        let into = self.slot(frame, "t");

        self.call_into(name, operation, &into, frame, at)
    }

    fn call_into(&mut self, name: &str, mut operation: Vec<(&'static str, String)>, into: &Place, frame: &Frame, at: &At) -> Result<String> {
        self.writable(at)?;
        let next = self.next(frame, at);
        let catch = self.catch.clone();
        let command = match name {
            "activity" => Some("ExecuteActivity"),
            "localActivity" => Some("ExecuteLocalActivity"),
            "child" => Some("ExecuteChildWorkflow"),
            "nexus" => Some("ExecuteNexusOperation"),
            "signalChild" | "signalExternal" => Some("SignalExternalWorkflow"),
            "cancelExternal" => Some(CANCEL_EXTERNAL),
            "continueAsNew" => Some("ContinueAsNew"),
            "timer" | "awaitWithTimeout" => Some("NewTimer"),
            "sideEffect" => Some("SideEffect"),
            _ => None,
        };
        if name == "continueAsNew" {
            self.continuations += 1;
        }
        if let Some(command) = command {
            let sent = operation.iter().find(|(field, _)| *field == "name").map(|(_, value)| parse_value(value));
            self.locate(command, sent.as_ref().and_then(Value::as_str).unwrap_or_default(), at);
        }
        self.awaits |= matches!(name, "await" | "awaitWithTimeout");
        self.cleanups.extend(self.block.clone().filter(|_| self.in_cleanup).map(|block| (block, format!("{}:{}", at.file, at.line))));
        operation.insert(0, ("call", tla::string(name)));
        let fields = vec![
            ("operation", tla::record(&operation)),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("catch", tla::string(&catch)),
        ];
        self.finish("call", fields, &[&next, &catch], &next, at)?;

        Ok(self.load(into))
    }

    pub(crate) fn locate(&mut self, command: &str, name: &str, at: &At) {
        let key = position_key(command, name);
        let position = format!("{}:{}", at.file, at.line);
        if self.located.insert((key.clone(), position.clone())) {
            self.positions.entry(key).or_default().push(position);
        }
    }

    fn place(&self, name: &str, frame: &Rc<Frame>) -> Option<Place> {
        if let Some(place) = frame.slots.borrow().get(name) {
            return Some(place.clone());
        }
        let is_shared = name == "this" || frame.environment.function.refers(name);
        let parent = frame.parent.as_ref().filter(|_| frame.link == Link::Inline && is_shared)?;

        self.place(name, parent)
    }

    fn declare(&mut self, name: &str, frame: &Rc<Frame>) -> Place {
        if let Some(place) = self.place(name, frame) {
            return place;
        }
        let place = self.slot(frame, name);
        frame.slots.borrow_mut().insert(name.into(), place.clone());

        place
    }

    fn share_variables(&mut self, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let function = frame.environment.function.clone();
        for name in function.shared() {
            if function.refers(name) || self.types.variable(name, &frame.environment)?.is_static() {
                continue;
            }
            if let Some(parameter) = function.parameters.iter().find(|parameter| parameter.by_reference && parameter.name == name) {
                match self.place(name, frame) {
                    Some(place) if place.is_cell => continue,
                    _ => return unsupported(&parameter.at, "parameter by reference that a closure captures by reference"),
                }
            }
            let value = self.place(name, frame).map_or_else(|| NULL.into(), |place| self.load(&place));
            let place = self.declare(name, frame);
            let (state, slot) = (self.state(), tla::identifier(&place.slot));
            self.step(&format!("[{state} EXCEPT !.heap = Append(@, [value |-> {value}]), !.scopes[c].vars.{slot} = Object(Len({state}.heap) + 1)]"), at)?;
            frame.slots.borrow_mut().insert(name.into(), Place { is_cell: true, ..place });
        }

        Ok(())
    }

    fn captured(&mut self, name: &str, function: &Function, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if !function.refers(name) {
            return self.read(name, frame, at);
        }

        match self.place(name, frame).filter(|place| place.is_cell) {
            Some(place) => Ok(place.held(&self.state())),
            None => unsupported(at, "effect in a condition"),
        }
    }

    fn bind_values(&self, frame: &Frame, values: &[(String, String)]) {
        let state = self.state();
        let bound = values.iter().map(|(name, value)| match frame.environment.function.refers(name) {
            true => (name.clone(), cell(&state, value)),
            false => (name.clone(), value.clone()),
        });
        frame.bindings.borrow_mut().extend(bound);
    }

    fn binding(name: &str, frame: &Rc<Frame>) -> Option<String> {
        if let Some(binding) = frame.bindings.borrow().get(name) {
            return Some(binding.clone());
        }
        let is_shared = name == "this" || frame.environment.function.refers(name);
        let parent = frame.parent.as_ref().filter(|_| frame.link == Link::Inline && is_shared && !frame.slots.borrow().contains_key(name))?;

        Self::binding(name, parent)
    }

    fn read(&mut self, name: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let Some(binding) = Self::binding(name, frame) {
            return Ok(binding);
        }
        if let Some(place) = self.place(name, frame) {
            return Ok(self.load(&place));
        }
        if name == "this" {
            return Ok(WORKFLOW_OBJECT.into());
        }
        if self.pure {
            return Err(Error::at(at, format!("The variable ${name} is not defined")));
        }
        let place = self.declare(name, frame);

        Ok(self.load(&place))
    }

    fn write(&mut self, name: &str, value: String, frame: &Rc<Frame>, at: &At) -> Result<()> {
        if self.pure {
            if frame.environment.function.refers(name) {
                return unsupported(at, "effect in a condition");
            }
            frame.bindings.borrow_mut().insert(name.into(), value);
            return Ok(());
        }
        let place = self.declare(name, frame);

        self.store(&place, &value, at)
    }

    fn statements(&mut self, statements: &[Statement], frame: &Rc<Frame>) -> Result<()> {
        for statement in statements {
            self.statement(statement, frame)?;
            if self.types.ends(statement, &frame.environment)? {
                break;
            }
        }

        Ok(())
    }

    fn statement(&mut self, statement: &Statement, frame: &Rc<Frame>) -> Result<()> {
        let at = &statement.at;
        match &statement.kind {
            StatementKind::Expression(value) => {
                let is_unknown = |expression: &Expr| self.types.is_unknown(&self.expression_type(expression, &frame.environment)?);
                if matches!(value.node, Node::StaticMethod { .. }) && is_unknown(value)? {
                    return Err(self.unknown_call(at, value, frame)?);
                }
                self.expression(value, frame).map(drop)
            }
            StatementKind::Return(value) => self.leave(value.as_ref(), true, frame, at),
            StatementKind::If { clauses, otherwise } => self.condition(clauses, otherwise, frame, at),
            StatementKind::For { init, conditions, advance, body } if init.is_empty() && advance.is_empty() && spins(conditions, body) => endless(at),
            StatementKind::DoWhile { body, condition } if spins(std::slice::from_ref(condition), body) => endless(at),
            StatementKind::For { init, conditions, advance, body } => self.repeat(init, conditions, advance, body, frame, at),
            StatementKind::Foreach { array, key, value, body } => self.iterate(array, key.as_ref(), value, body, frame, at),
            StatementKind::DoWhile { body, condition } => self.repeat_after(body, condition, frame, at),
            StatementKind::Break(levels) => self.leave_loop(*levels, true, frame, at),
            StatementKind::Continue(levels) => self.leave_loop(*levels, false, frame, at),
            StatementKind::Try { body, catches, finally } => self.guard(body, catches, finally.as_ref(), frame, at),
            StatementKind::Switch { subject, cases } => self.switch(subject, cases, frame, at),
            StatementKind::Unset(values) => values.iter().try_for_each(|value| self.unset(value, frame)),
            StatementKind::Block(body) => self.statements(body, frame),
            StatementKind::Nothing | StatementKind::Label(_) => Ok(()),
            StatementKind::Goto(_) => unsupported(at, "goto to a label that is not in a statement list around it"),
            StatementKind::Unsupported(reason) => unsupported(at, reason),
        }
    }

    fn leave(&mut self, value: Option<&Expr>, reachable: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let mut kind = value.map_or_else(|| Ok(Kind::Null.into()), |value| self.expression_type(value, &frame.environment))?;
        if let Some(value) = value.filter(|_| self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function))) {
            let origin = self.origin(value, &kind);
            self.record_origin(RESULT_ORIGIN.into(), origin);
        }
        let continuations = self.continuations;
        let function = frame.environment.function.clone();
        let is_coroutine = frame.returns.is_none();
        let delegated = value.filter(|_| is_coroutine && kind.kind == Kind::Generator && !function.is_generator());
        if let Some(value) = delegated.filter(|value| is_in_try(value, &function)) {
            return unsupported(&value.at, "return of a generator in a try statement");
        }
        let catch = self.catch.clone();
        let mut result = match (delegated, value) {
            (Some(value), _) => self.delegate(value, true, frame)?,
            (None, Some(value)) => self.expression(value, frame)?,
            (None, None) => NULL.into(),
        };
        self.catch = catch;
        let continues = self.continuations > continuations;
        let declared = function.result.as_ref().filter(|hint| !function.is_generator() && !matches!(hint, Hint::Name(name) if name == "void"));
        let fits = match declared {
            Some(hint) if value.is_some() && kind.kind != Kind::Never => {
                self.fits(hint, &kind, &frame.environment.scope)?
                    || self.accepts(hint, &kind, &frame.environment.scope)?.is_none()
                        && self.assumes_fit(&kind, hint, &format!("the result of {}::{}()", frame.environment.scope, function.name), at)?
            }
            _ => true,
        };
        if let Some(hint) = declared.filter(|_| !fits || value.is_none() && reachable) {
            let problem = match value {
                None if matches!(hint, Hint::Name(name) if name == "never") => Some("never-returning method must not implicitly return".to_string()),
                None => hint_name(hint).map(|name| format!("Return value must be of type {name}, none returned")),
                Some(_) if self.accepts(hint, &kind, &frame.environment.scope)? == Some(true) => {
                    hint_name(hint).map(|name| format!("Return value must be of type {name}, null returned"))
                }
                Some(_) if kind.kind == Kind::Null || self.accepts(hint, &kind, &frame.environment.scope)? == Some(false) && self.is_strict(at)? => {
                    given_name(&kind).zip(hint_name(hint)).map(|(given, name)| format!("Return value must be of type {name}, {given} returned"))
                }
                Some(_) => return unsupported(at, "return of a value that can fail the return type"),
            };
            let Some(problem) = problem.filter(|_| function.shape == Shape::Method) else {
                return unsupported(at, "return of a value that can fail the return type");
            };
            let message = format!("{}::{}(): {problem}", frame.environment.scope, function.name);
            if value.is_none() || self.accepts(hint, &kind, &frame.environment.scope)? != Some(true) {
                return self.type_error(&message, frame, at);
            }
            let place = self.slot(frame, "result");
            self.store(&place, &result, at)?;
            let (failed, returned) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{} = Null", self.load(&place)), &failed, &returned, &failed, at)?;
            self.type_error(&message, frame, at)?;
            self.jump(&returned, &returned, at)?;
            result = self.load(&place);
        }
        if delegated.is_some() {
            kind = kind.element_or_mixed();
        }
        let follows = is_coroutine && kind.is(&[Kind::Promise, Kind::Scope]);
        let gives_object = kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object || holds_object(element));
        if let Some(value) = value.filter(|_| follows && gives_object)
            && !self.starts_operation(value, frame)?
        {
            return unsupported(at, "return of a promise that gives an object");
        }
        match kind.kind {
            Kind::Never => return Ok(()),
            Kind::Ambiguous => return Err(Error::refused(at, "The type of the returned value is not known", &RETURN_TYPE)),
            Kind::Generator if is_coroutine => return unsupported(at, "generator as the result of a coroutine"),
            _ if is_coroutine && self.library_call.is_none() && self.types.is_unknown(&kind)? => {
                let owner = if frame.environment.function.shape == Shape::Method { "method" } else { "closure" };
                return Err(Error::refused(at, format!("Unsupported value that the model does not know as the result of a {owner}"), &RETURN_TYPE));
            }
            _ if follows && kind.nullable => return unsupported(at, "nullable promise"),
            _ if follows => result = self.promise(result, &kind),
            _ => {}
        }
        if frame.exports {
            result = if follows { self.export(result, &kind, at)? } else { self.encoded(result, &kind, at)? };
        }

        if let Some((block, slot)) = &frame.returns {
            self.store(slot, &result, at)?;
            return self.unwind(frame, 0, &mut |compiler| {
                let next = compiler.next(frame, at);
                compiler.jump(block, &next, at)
            });
        }
        if reachable && !continues && self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function)) {
            self.locate("CompleteWorkflow", "", at);
        }
        if !frame.has_finally() {
            return self.finish_return(result, follows, frame, at);
        }
        let slot = self.slot(frame, "result");
        self.store(&slot, &result, at)?;
        self.unwind(frame, 0, &mut |compiler| compiler.finish_return(compiler.load(&slot), follows, frame, at))
    }

    fn starts_operation(&self, expression: &Expr, frame: &Frame) -> Result<bool> {
        Ok(match &expression.node {
            Node::Method { owner, .. } => self.types.of(owner, &frame.environment)?.is(&[Kind::Activity, Kind::Child, Kind::Nexus]),
            Node::StaticMethod { class, name, .. } => class == WORKFLOW && name.starts_with("execute"),
            _ => false,
        })
    }

    fn finish_return(&mut self, value: String, follows: bool, frame: &Frame, at: &At) -> Result<()> {
        let next = self.next(frame, at);

        self.finish("return", vec![("value", value), ("follow", tla::boolean(follows).into())], &[], &next, at)
    }

    fn unwind(&mut self, frame: &Rc<Frame>, depth: usize, exit: &mut dyn FnMut(&mut Self) -> Result<()>) -> Result<()> {
        let controls = frame.controls.borrow().clone();
        let catch = self.catch.clone();
        while frame.controls.borrow().len() > depth {
            let control = frame.controls.borrow_mut().pop();
            if let Some(Control::Finally { body, catch }) = control {
                self.catch = catch;
                self.statements(&body, frame)?;
            }
        }
        exit(self)?;
        *frame.controls.borrow_mut() = controls;
        self.catch = catch;

        Ok(())
    }

    fn condition(&mut self, clauses: &[(Expr, Vec<Statement>)], otherwise: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let end = self.next(frame, at);
        if let Some(first) = clauses.iter().position(|(condition, _)| condition.any(&mut is_replaying)) {
            let mut guarded = clauses[first..].iter().flat_map(|(_, body)| body).chain(otherwise);
            if guarded.all(|statement| self.only_logs(statement, frame)) {
                for (condition, _) in clauses {
                    condition.walk(&mut |part| {
                        self.log_guards.insert(std::ptr::from_ref(part));
                    });
                }
            }
        }
        for (condition, body) in clauses {
            match self.types.absent_test(condition, &frame.environment)? {
                Some(false) => continue,
                Some(true) => {
                    self.statements(body, frame)?;
                    return self.jump(&end, &end, at);
                }
                None => {}
            }
            let at = &condition.at;
            let (then, next) = (self.next(frame, at), self.next(frame, at));
            if !self.leaves_loop(condition, &then, &next, frame, at)? {
                let condition = self.truth(condition, frame)?;
                self.branch(&condition, &then, &next, &then, at)?;
            }
            self.statements(body, frame)?;
            self.jump(&end, &next, at)?;
        }
        self.statements(otherwise, frame)?;

        self.jump(&end, &end, at)
    }

    fn only_logs(&self, statement: &Statement, frame: &Rc<Frame>) -> bool {
        match &statement.kind {
            StatementKind::Block(body) => body.iter().all(|statement| self.only_logs(statement, frame)),
            StatementKind::Expression(Expr { node: Node::Method { owner, arguments, .. }, .. }) => {
                self.types.of(owner, &frame.environment).is_ok_and(|kind| kind.kind == Kind::Logger)
                    && !arguments.iter().any(|argument| argument.value.any(&mut is_effect))
            }
            _ => false,
        }
    }

    fn repeat(&mut self, init: &[Expr], conditions: &[Expr], advance: &[Expr], body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        for expression in init {
            self.expression(expression, frame)?;
        }
        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        let before = self.block.clone();
        if body.iter().any(|statement| statement.any(&mut |node| is_write(node) || matches!(node, Node::Yield(_) | Node::YieldFrom(_)))) {
            self.follow_exits(conditions, body, before.as_ref(), at);
        }
        self.jump(&head, &head, at)?;
        self.loops += 1;
        let (condition, rounds) = self.loop_condition(conditions, suspends_each_round(body), frame, at)?;
        self.branch(&condition, &inner, &end, &inner, at)?;
        if let Some(rounds) = rounds {
            self.count_rounds(before.as_deref(), &rounds, MOST_ROUNDS, frame, at)?;
        }
        let spins = init.is_empty() && advance.is_empty() && !suspends_each_round(body);
        let outer = std::mem::replace(&mut self.spinning, spins);
        self.looped(body, &end, &next, frame)?;
        self.spinning = outer;
        self.jump(&next, &next, at)?;
        for expression in advance {
            self.expression(expression, frame)?;
        }
        self.loops -= 1;

        self.jump(&head, &end, at)
    }

    fn repeat_after(&mut self, body: &[Statement], condition: &Expr, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let (head, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at));
        let before = self.block.clone();
        self.jump(&head, &head, at)?;
        self.loops += 1;
        let outer = std::mem::replace(&mut self.spinning, !suspends_each_round(body));
        self.looped(body, &end, &next, frame)?;
        self.spinning = outer;
        self.jump(&next, &next, at)?;
        let (condition, rounds) = self.loop_condition(std::slice::from_ref(condition), suspends_each_round(body), frame, at)?;
        self.loops -= 1;
        let Some(rounds) = rounds else {
            return self.branch(&condition, &head, &end, &end, at);
        };
        let again = self.next(frame, at);
        self.branch(&condition, &again, &end, &again, at)?;
        self.count_rounds(before.as_deref(), &rounds, MOST_ROUNDS - 1, frame, at)?;

        self.jump(&head, &end, at)
    }

    fn loop_condition(&mut self, conditions: &[Expr], is_suspended: bool, frame: &Rc<Frame>, at: &At) -> Result<(String, Option<Rounds>)> {
        let outer = (std::mem::replace(&mut self.looping, &*at.file != PRELUDE_FILE), self.rounds.take());
        let spinning = std::mem::replace(&mut self.spinning, !is_suspended);
        let mut condition = tla::boolean(true).to_string();
        for expression in conditions {
            condition = self.truth(expression, frame)?;
        }
        let rounds = self.rounds.take();
        (self.looping, self.rounds) = outer;
        self.spinning = spinning;
        if rounds.is_some() {
            self.bound_loop(" in which its condition uses a value that the model does not know", at);
        }

        Ok((condition, rounds))
    }

    fn count_rounds(&mut self, before: Option<&str>, rounds: &Rounds, most: usize, frame: &Rc<Frame>, at: &At) -> Result<()> {
        if let Some(block) = before.and_then(|name| self.blocks.get_mut(name)) {
            block.append(&rounds.count.write(&block.state, "0"));
            block.append(&rounds.asked.write(&block.state, tla::boolean(false)));
        }
        let (stop, inner) = (self.next(frame, at), self.next(frame, at));
        let is_last = format!("{} /\\ {} >= {most}", self.load(&rounds.asked), self.load(&rounds.count));
        self.branch(&is_last, &stop, &inner, &stop, at)?;
        self.finish("cut", vec![("loop", tla::string(&more_rounds(self.shown(at))))], &[], &inner, at)?;
        self.store(&rounds.count, &format!("{} + (IF {} THEN 1 ELSE 0)", self.load(&rounds.count), self.load(&rounds.asked)), at)?;
        self.store(&rounds.asked, tla::boolean(false), at)
    }

    fn bound_loop(&mut self, reason: &str, at: &At) {
        let at = &self.shown(at).clone();
        let rounds = more_rounds(at);
        if !self.bounded_loops.contains(&rounds) {
            self.bounded_loops.push(rounds);
        }
        self.assume(format!("The model runs at most {MOST_ROUNDS} rounds of the loop in {}{reason}.", place(at)));
    }

    fn looped(&mut self, body: &[Statement], exit: &str, next: &str, frame: &Rc<Frame>) -> Result<()> {
        frame.controls.borrow_mut().push(Control::Loop { exit: exit.into(), next: next.into() });
        self.statements(body, frame)?;
        frame.controls.borrow_mut().pop();

        Ok(())
    }

    fn iterate(&mut self, array: &Expr, key: Option<&Expr>, value: &Expr, body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if let Some(called) = self.types.listed(array, &frame.environment)?
            && let Node::Method { owner, name, arguments } = &array.node
        {
            let kind = self.types.returned(&called)?;
            let is_nullable = self.types.of(owner, &frame.environment)?.nullable;
            let owner = self.receiver(owner, name, is_nullable, frame, at)?;
            let pairs = self.inline_function(called, owner, arguments, false, frame, at)?;
            return self.iterate_list((&pairs, &kind), None, &crate::prelude::pair(key, value), body, frame, at);
        }
        let kind = self.types.of(array, &frame.environment)?;
        if let Some(element) = self.types.unknown_element(&kind)? {
            return self.iterate_unknown((array, &element), key, value, body, frame, at);
        }
        if kind.kind != Kind::Array {
            if let Some(name) = self.types.untyped_operation(array, &frame.environment)? {
                return Err(Error::refused(at, format!("Unsupported foreach over the result of {name}, which has no declared type"), &UNTYPED_RESULT));
            }
            if let Some(name) = self.types.operation_name(array, &frame.environment)? {
                let results = format!("\"results\": {{\"{name}\": [<result>]}}");
                let cause = if kind.is_opaque() { "for which the tool has no value" } else { "which has no declared type" };
                return Err(Error::refused(at, format!("Unsupported foreach over the result of {name}, {cause}"), &Action::Give(&results)));
            }
            if kind.is_opaque() {
                let (origin, _) = self.types.unknown_origin(array, &frame.environment)?;
                let source = origin.strip_prefix("on ").map_or_else(|| format!("the value of {origin}"), str::to_string);
                return Err(Error::refused(
                    at,
                    format!("Unsupported foreach over {source}, so the model does not know the count of iterations"),
                    &CANNOT_CHECK,
                ));
            }
            let typed = Action::Change("an array with a declared item type, for example the docblock @var list<string>");
            return Err(Error::refused(at, format!("Unsupported foreach over the type {}", kind.kind), &typed));
        }
        if let (Node::Variable(key), Node::Function { arguments, .. }) = (&value.node, &array.node)
            && key.starts_with(REFERENCE_KEY)
            && arguments.iter().filter_map(|argument| target_variable(&argument.value)).any(|name| self.place(name, frame).is_some_and(|place| place.is_cell))
        {
            return unsupported(at, "foreach by reference of an array that a closure captures by reference");
        }
        let array = self.expression(array, frame)?;

        self.iterate_list((&array, &kind), key, value, body, frame, at)
    }

    fn iterate_list(&mut self, (array, kind): (&str, &Type), key: Option<&Expr>, value: &Expr, body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let (items, index) = (self.slot(frame, "items"), self.slot(frame, "index"));
        self.store(&items, array, at)?;
        self.store(&index, "1", at)?;

        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let condition = format!("{} <= Len({})", self.load(&index), self.load(&items));
        self.branch(&condition, &inner, &end, &inner, at)?;
        self.loops += 1;
        let entry = format!("{}[{}]", self.load(&items), self.load(&index));
        self.assign(value, format!("{entry}.value"), &kind.element_or_mixed(), frame)?;
        if let Some(key) = key {
            let entry = format!("{}[{}]", self.load(&items), self.load(&index));
            self.assign(key, format!("{entry}.key"), &Kind::Mixed.into(), frame)?;
        }
        self.looped(body, &end, &next, frame)?;
        self.loops -= 1;
        self.jump(&next, &next, at)?;
        let following = format!("{} + 1", self.load(&index));
        self.store(&index, &following, at)?;
        self.jump(&head, &end, at)?;
        self.store(&items, NULL, at)?;

        self.store(&index, NULL, at)
    }

    fn iterate_unknown(
        &mut self,
        (array, element): (&Expr, &Type),
        key: Option<&Expr>,
        value: &Expr,
        body: &[Statement],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<()> {
        self.expression(array, frame)?;
        if let Some(class) = element.class.as_deref().filter(|class| self.project.is_own(class)) {
            self.assume(format!(
                "The tool takes each element of the array in {} as an object of the class {class}, because the doc comment of the property gives this class. This needs a data converter of the project, because the JSON converter of the SDK gives an array.",
                place(at)
            ));
        }
        let rounds = self.new_rounds(frame);
        self.store(&rounds.count, "0", at)?;
        self.store(&rounds.asked, tla::boolean(false), at)?;
        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let outer = (std::mem::replace(&mut self.looping, true), self.rounds.replace(rounds.clone()));
        let question = Question { text: format!("{} has one more element", self.source_text(array)), parts: vec![array], normal: None, lasts: false };
        let condition = self.guess(&question, frame, at);
        (self.looping, self.rounds) = outer;
        self.branch(&condition?, &inner, &end, &inner, at)?;
        self.count_rounds(None, &rounds, MOST_ROUNDS, frame, at)?;
        self.assign(value, OPAQUE.into(), element, frame)?;
        if let Some(key) = key {
            self.assign(key, OPAQUE.into(), &Type::opaque("mixed"), frame)?;
        }
        self.looped(body, &end, &next, frame)?;
        self.jump(&next, &next, at)?;
        self.bound_loop(", because the model does not know the array", at);

        self.jump(&head, &end, at)
    }

    fn leave_loop(&mut self, levels: usize, is_break: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let controls = frame.controls.borrow().clone();
        let loops = controls.iter().enumerate().rev().filter_map(|(depth, control)| match control {
            Control::Loop { exit, next } => Some((depth, if is_break { exit } else { next })),
            Control::Finally { .. } => None,
        });
        let Some(index) = levels.checked_sub(1) else {
            return Err(Error::at(at, "The level 0 of break or continue is not valid in PHP"));
        };
        let Some((depth, target)) = loops.into_iter().nth(index) else {
            return Err(Error::at(at, "The statement is not in a loop"));
        };

        self.unwind(frame, depth + 1, &mut |compiler| {
            let next = compiler.next(frame, at);
            compiler.jump(target, &next, at)
        })
    }

    fn subject(&mut self, subject: &Expr, frame: &Rc<Frame>, at: &At) -> Result<Place> {
        if let Node::Variable(name) = &subject.node
            && let Some(place) = self.place(name, frame)
        {
            return Ok(place);
        }
        let place = self.slot(frame, "subject");
        let value = self.expression(subject, frame)?;
        self.store(&place, &value, at)?;

        Ok(place)
    }

    fn switch(&mut self, subject: &Expr, cases: &[Case], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let kind = self.expression_type(subject, &frame.environment)?;
        let place = self.subject(subject, frame, at)?;

        let end = self.next(frame, at);
        let bodies: Vec<_> = cases.iter().map(|case| self.next(frame, &case.at)).collect();
        let mut default = &end;
        for (case, body) in cases.iter().zip(&bodies) {
            let Some(condition) = &case.condition else {
                default = body;
                continue;
            };
            let value = self.expression(condition, frame)?;
            let other = self.expression_type(condition, &frame.environment)?;
            let test = if kind.is_opaque() || other.is_opaque() {
                let text = format!("{} == {}", self.operand_text(subject), self.operand_text(condition));
                let normal = if is_constant(condition) { comparison(Operator::Equal, &self.load(&place), &value) } else { None };
                self.guess(&Question { text, parts: vec![subject, condition], normal, lasts: true }, frame, &case.at)?
            } else {
                if !is_loosely_equal(subject, &kind, condition, &other) {
                    return unsupported(&case.at, "loose comparison");
                }
                equal(&self.load(&place), &kind, &value, &other, &case.at)?
            };
            let next = self.next(frame, &case.at);
            self.branch(&test, body, &next, &next, &case.at)?;
        }
        self.jump(default, &end, at)?;

        for (index, case) in cases.iter().enumerate() {
            self.block = Some(bodies[index].clone());
            self.looped(&case.body, &end, &end, frame)?;
            self.jump(bodies.get(index + 1).unwrap_or(&end), &end, &case.at)?;
        }

        Ok(())
    }

    fn guard(&mut self, body: &[Statement], catches: &[Catch], finally: Option<&Rc<Vec<Statement>>>, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let outer = self.catch.clone();
        let (end, dispatch) = (self.next(frame, at), self.next(frame, at));
        let rethrow = finally.map(|_| self.next(frame, at));
        self.handles_cancellation |= finally.is_some();
        for class in catches.iter().flat_map(|catch| &catch.classes) {
            self.handles_cancellation |= self.project.is_a(CANCELED_FAILURE, class)? || self.project.is_a(class, CANCELED_FAILURE)?;
        }
        if let Some(finally) = finally {
            frame.controls.borrow_mut().push(Control::Finally { body: finally.clone(), catch: outer.clone() });
        }

        self.catch = dispatch.clone();
        self.statements(body, frame)?;
        self.catch = rethrow.clone().unwrap_or_else(|| outer.clone());
        self.leave_guard(&end, &dispatch, finally.is_some(), frame, at)?;

        for catch in catches {
            let (inner, next) = (self.next(frame, &catch.at), self.next(frame, &catch.at));
            let sets: Vec<_> = catch.classes.iter().map(|class| self.subclasses(class)).collect();
            let condition = format!("{}.class \\in {}", self.error(), if sets.len() == 1 { sets[0].clone() } else { format!("({})", sets.join(" \\cup ")) });
            self.branch(&condition, &inner, &next, &inner, &catch.at)?;
            if let Some(name) = &catch.variable {
                self.write(name, self.error(), frame, &catch.at)?;
            }
            self.cleanup(&catch.body, frame)?;
            self.leave_guard(&end, &next, finally.is_some(), frame, at)?;
        }

        if let (Some(rethrow), Some(finally)) = (rethrow, finally) {
            self.jump(&rethrow, &rethrow, at)?;
            frame.controls.borrow_mut().pop();
            let saved = self.slot(frame, "error");
            self.store(&saved, &self.error(), at)?;
            let replaced = self.next(frame, at);
            self.catch = replaced.clone();
            self.cleanup(finally, frame)?;
            self.catch = outer;
            self.throw(self.load(&saved), frame, at)?;
            self.block = Some(replaced);
            self.throw(format!("Chained({}, {})", self.error(), self.load(&saved)), frame, at)?;
        } else {
            self.throw(self.error(), frame, at)?;
        }
        self.block = Some(end);

        Ok(())
    }

    fn cleanup(&mut self, body: &[Statement], frame: &Rc<Frame>) -> Result<()> {
        let outer = std::mem::replace(&mut self.in_cleanup, true);
        let compiled = self.statements(body, frame);
        self.in_cleanup = outer;

        compiled
    }

    fn error(&self) -> String {
        format!("{}.scopes[c].error", self.state())
    }

    fn leave_guard(&mut self, end: &str, next: &str, has_finally: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let depth = frame.controls.borrow().len() - usize::from(has_finally);

        self.unwind(frame, depth, &mut |compiler| compiler.jump(end, next, at))
    }

    pub(crate) fn subclasses(&mut self, class: &str) -> String {
        let name = format!("Subclasses_{}", tla::identifier(class));
        self.caught.insert(name.clone(), class.into());

        name
    }

    fn unset(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let Node::Index { array, key: Some(key) } = &value.node else {
            return unsupported(&value.at, "unset");
        };
        if matches!(base(array).node, Node::StaticProperty { .. } | Node::StaticVariable(_)) {
            let target = self.target(value, false, frame)?;
            return self.write_target(&target, NULL.into(), &Kind::Null.into(), frame);
        }
        if self.types.of(key, &frame.environment)?.is_opaque() {
            return unsupported(&value.at, "unset of an array element with a key that the model does not know");
        }
        let values = self.operands(&[array, key], frame)?;
        let kind = self.types.of(array, &frame.environment)?;
        if kind.kind == Kind::Opaque {
            if !is_unknown_array(&kind) {
                self.assume_safe("the type of the array of unset()", "the operation raises no PHP error", "unset()", &value.at);
            }
            return self.assign(array, OPAQUE.into(), &kind, frame);
        }
        self.shortened.get_or_insert_with(|| value.at.clone());

        self.assign(array, format!("Without({}, {})", values[0], self.key(key, &values[1], frame)?), &Type::list(None), frame)
    }

    fn assign(&mut self, target: &Expr, value: String, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let at = &target.at;
        match &target.node {
            Node::Variable(name) => self.write(name, value, frame, at),
            Node::Property { owner, nullsafe: false, .. } if self.types.of(owner, &frame.environment)?.is_opaque() => {
                self.expression(owner, frame)?;
                self.write_to_unknown_object(kind, at);
                Ok(())
            }
            Node::Property { owner, name, nullsafe: false } => {
                let value = self.check_assigned(owner, name, value, kind, frame, at)?;
                if let Type { kind: Kind::Object, class: Some(class), .. } = self.types.of(owner, &frame.environment)?
                    && let Some(property) = self.project.property(&class, name)?
                {
                    self.types.learn_property(&property, kind.clone())?;
                }
                self.check_readonly(owner, name, frame, at)?;
                let owner = self.object(owner, frame)?;
                self.store_property(&owner, name, &value, at)
            }
            Node::Index { .. } => {
                let resolved = self.target(target, false, frame)?;
                self.write_target(&resolved, value, kind, frame)
            }
            Node::Array(items) => {
                let is_unknown = kind.kind == Kind::Opaque;
                let source = self.slot(frame, "list");
                self.store(&source, &value, at)?;
                for (position, item) in items.iter().enumerate() {
                    if let Some(Item { key: Some(key), value }) = item
                        && self.types.of(key, &frame.environment)?.is_opaque()
                    {
                        self.expression(key, frame)?;
                        self.assign(value, OPAQUE.into(), &Kind::Opaque.into(), frame)?;
                    } else if let Some(Item { key, value }) = item {
                        let kind = kind.at_key(key.as_ref(), position);
                        let key = match key {
                            Some(key) => {
                                let index = self.expression(key, frame)?;
                                self.key(key, &index, frame)?
                            }
                            None => position.to_string(),
                        };
                        let element = if is_unknown { OPAQUE.into() } else { format!("Get({}, {key})", self.load(&source)) };
                        self.assign(value, element, &kind, frame)?;
                    }
                }
                Ok(())
            }
            Node::StaticVariable(_) => Ok(()),
            Node::StaticProperty { class, name } => {
                let hint = self.types.static_hint(at, class, name, &frame.environment)?;
                let fits = match &hint {
                    Some(hint) => {
                        self.fits(hint, kind, &frame.environment.scope)? || self.assumes_fit(kind, hint, &format!("the static property ${name}"), at)?
                    }
                    None => true,
                };
                if fits { Ok(()) } else { unsupported(at, "assignment that can fail the type of the static property") }
            }
            _ => unsupported(at, "assignment"),
        }
    }

    fn write_to_unknown_object(&mut self, written: &Type, at: &At) {
        self.assume_safe("the object that the workflow changes", "the change raises no PHP error", "the change of the object", at);
        let place = place(self.shown(at));
        self.assume(format!("The model assumes that the object that the workflow changes in {place} is not an object that the workflow made."));
        self.calls.push(Call { block: self.block.clone(), gets_known_object: false });
        self.leaks |= written.may_hold_known_object();
        self.unknown_write.get_or_insert_with(|| at.clone());
    }

    fn target<'e>(&mut self, expression: &'e Expr, early: bool, frame: &Rc<Frame>) -> Result<Target<'e>> {
        let Node::Index { array, key } = &expression.node else {
            let is_property = matches!(expression.node, Node::Property { .. });
            if early && is_property && expression.any(&mut |node| matches!(node, Node::Index { key: Some(key), .. } if is_computed(key))) {
                return unsupported(&expression.at, "computed key in the owner of an assigned property");
            }
            return Ok(Target::Plain(expression));
        };
        let container = Box::new(self.target(array, early, frame)?);
        let key = match key.as_deref() {
            None => Key::Next,
            Some(key) if early && is_computed(key) => {
                let value = self.expression(key, frame)?;
                let place = self.slot(frame, "key");
                self.store(&place, &value, &key.at)?;
                Key::Early(key, place)
            }
            Some(key) => Key::Late(key),
        };

        Ok(Target::Element(array, container, key))
    }

    fn has_unknown_key(&self, key: &Key, frame: &Rc<Frame>) -> Result<bool> {
        match key {
            Key::Next => Ok(false),
            Key::Late(expression) | Key::Early(expression, _) => Ok(self.types.of(expression, &frame.environment)?.is_opaque()),
        }
    }

    fn key_of(&mut self, key: &Key, frame: &Rc<Frame>) -> Result<Option<String>> {
        let (expression, value) = match key {
            Key::Next => return Ok(None),
            Key::Late(expression) => (*expression, self.expression(expression, frame)?),
            Key::Early(expression, place) => (*expression, self.load(place)),
        };

        self.key(expression, &value, frame).map(Some)
    }

    fn read_target(&mut self, target: &Target, frame: &Rc<Frame>) -> Result<String> {
        match target {
            Target::Plain(expression) => self.expression(expression, frame),
            Target::Element(array, container, key) => {
                let current = self.read_target(container, frame)?;
                match self.key_of(key, frame)? {
                    Some(key) => Ok(format!("Get({current}, {key})")),
                    None => unsupported(&array.at, "read of an element without a key"),
                }
            }
        }
    }

    fn write_target(&mut self, target: &Target, value: String, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        match target {
            Target::Plain(expression) => self.assign(expression, value, kind, frame),
            Target::Element(array, container, key) if matches!(base(array).node, Node::StaticProperty { .. } | Node::StaticVariable(_)) => {
                if self.types.of(base(array), &frame.environment)?.class.as_deref() != Some("array") {
                    self.assume_safe("the static value", "the value is an array", "the write to the static value", &array.at);
                }
                self.key_of(key, frame)?;
                self.write_target(container, OPAQUE.into(), &Type::opaque("array"), frame)
            }
            Target::Element(array, container, key) => {
                let holder = self.types.of(array, &frame.environment)?;
                let scalar = tla::string("Cannot use a scalar value as an array");
                if holder.kind == Kind::Int && !holder.nullable {
                    return self.raise("Error", scalar, frame, &array.at).map(drop);
                }
                if holder.kind == Kind::Opaque || self.has_unknown_key(key, frame)? {
                    self.key_of(key, frame)?;
                    if holder.kind == Kind::Opaque && !is_unknown_array(&holder) {
                        self.write_to_unknown_object(kind, &array.at);
                        return self.write_target(container, OPAQUE.into(), &holder, frame);
                    }
                    self.leaks |= kind.may_hold_known_object();
                    return self.write_target(container, OPAQUE.into(), &Type::opaque("array"), frame);
                }
                let is_unknown = holder.is(&[Kind::Mixed, Kind::Ambiguous]);
                if !is_unknown && !holder.is(&[Kind::Array, Kind::Null, Kind::Never]) {
                    return unsupported(&array.at, format_args!("write into an element of the type {}", holder.kind));
                }
                let uninitialized = self.may_be_uninitialized(base(array), frame)?;
                let mut current = match container.as_ref() {
                    Target::Plain(expression) if uninitialized => self.quiet(expression, frame)?,
                    Target::Element(..) if uninitialized => {
                        return unsupported(&array.at, "write into a nested element of a typed property without a default value");
                    }
                    _ => self.read_target(container, frame)?,
                };
                if is_unknown && !self.pure {
                    let place = self.slot(frame, "container");
                    self.store(&place, &current, &array.at)?;
                    let (failed, written) = (self.next(frame, &array.at), self.next(frame, &array.at));
                    self.branch(&format!("IsScalar({})", self.load(&place)), &failed, &written, &failed, &array.at)?;
                    self.raise("Error", scalar, frame, &array.at)?;
                    self.jump(&written, &written, &array.at)?;
                    current = format!("Container({})", self.load(&place));
                } else if is_unknown {
                    return unsupported(&array.at, "write into an element of a value that can be a scalar in a condition");
                } else if holder.nullable
                    || holder.kind == Kind::Never
                    || uninitialized
                    || matches!(container.as_ref(), Target::Element(..))
                    || is_only_filled(array, &frame.environment.function)
                {
                    current = format!("(IF {current} = Null THEN <<>> ELSE {current})");
                }
                let value = match self.key_of(key, frame)? {
                    Some(key) => format!("Put({current}, {key}, {value})"),
                    None => {
                        self.pushed = true;
                        format!("Push({current}, {value})")
                    }
                };
                self.write_target(container, value, &Type::list(Some(kind.clone())), frame)
            }
        }
    }

    fn may_be_uninitialized(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<bool> {
        let Node::Property { owner, name, .. } = &expression.node else {
            return Ok(false);
        };
        match self.types.of(owner, &frame.environment)?.class {
            Some(class) => Ok(self.uninitialized(&class, name, frame)?.is_some()),
            None => Ok(false),
        }
    }

    fn check_quiet_element(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        if self.may_be_uninitialized(base(expression), frame)? {
            return unsupported(&expression.at, "element of a typed property without a default value in isset(), empty() or ??");
        }

        Ok(())
    }

    fn uninitialized(&self, class: &str, name: &str, frame: &Rc<Frame>) -> Result<Option<String>> {
        let Some(property) = self.project.properties(class)?.into_iter().find(|property| property.name == name) else {
            return Ok(None);
        };
        if property.hint.is_none() || property.default.is_some() {
            return Ok(None);
        }
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let is_assigned =
            |statement: &Statement| matches!(&statement.kind, StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) if is_this(target));
        let assigns = self.project.method(class, CONSTRUCTOR)?.is_some_and(|constructor| {
            constructor.parameters.iter().any(|parameter| parameter.promoted && parameter.name == name)
                || constructor
                    .body
                    .iter()
                    .take_while(|statement| !matches!(statement.kind, StatementKind::Return(_)))
                    .position(is_assigned)
                    .is_some_and(|position| !self.may_miss_a_write(class, &constructor.body[..=position], frame))
        });
        let mut current = Some(frame);
        while let Some(caller) = current {
            if caller.environment.function.name == CONSTRUCTOR {
                return Ok(Some(property.scope));
            }
            current = caller.parent.as_ref();
        }

        Ok((!assigns).then_some(property.scope))
    }

    fn check_initialized(&mut self, id: String, declaring: &str, name: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let field = tla::identifier(name);
        let message = format!("Typed property {declaring}::${name} must not be accessed before initialization");

        self.check_value(&id, |compiler, id| format!("{id} /= Null /\\ {}.heap[{id}.object].{field} = Uninitialized", compiler.state()), &message, frame, at)
    }

    fn check_value(&mut self, value: &str, fails: impl Fn(&Self, &str) -> String, message: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let place = self.slot(frame, "owner");
        self.store(&place, value, at)?;
        let (failed, read) = (self.next(frame, at), self.next(frame, at));
        let test = fails(self, &self.load(&place));
        self.branch(&test, &failed, &read, &failed, at)?;
        self.raise("Error", tla::string(message), frame, at)?;
        self.jump(&read, &read, at)?;

        Ok(self.load(&place))
    }

    fn check_condition_reads(&mut self, function: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let [Statement { kind: StatementKind::Return(Some(returned)), .. }] = function.body.as_slice() else {
            return Ok(());
        };
        let mut reads = vec![];
        first_reads(returned, &mut reads);
        let class = frame.environment.class.clone();
        for name in reads {
            if self.is_unset(&class, name)? || self.is_assigned_before(function, name, frame) {
                continue;
            }
            if let Some(declaring) = self.uninitialized(&class, name, frame)? {
                let this = self.object(&Expr { at: at.clone(), node: Node::Variable("this".into()) }, frame)?;
                self.check_initialized(this, &declaring, name, frame, at)?;
            }
        }

        Ok(())
    }

    fn is_initialized_in_condition(&self, owner: &Expr, name: &str, frame: &Rc<Frame>) -> Result<bool> {
        let Some(routine) = frame.parent.as_ref().filter(|_| frame.link == Link::Condition) else {
            return Ok(false);
        };
        if !matches!(&owner.node, Node::Variable(this) if this == "this") || self.is_unset(&frame.environment.class, name)? {
            return Ok(false);
        }
        let condition = &frame.environment.function;
        let mut reads = vec![];
        if let [Statement { kind: StatementKind::Return(Some(returned)), .. }] = condition.body.as_slice()
            && self.checked_conditions.contains(&Rc::as_ptr(condition))
        {
            first_reads(returned, &mut reads);
        }

        Ok(reads.contains(&name) || self.is_assigned_before(condition, name, routine))
    }

    fn is_unset(&self, class: &str, name: &str) -> Result<bool> {
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let mut unsets = false;
        for method in self.project.methods(class)? {
            for statement in &method.body {
                statement.walk(&mut |inner| unsets |= matches!(&inner.kind, StatementKind::Unset(values) if values.iter().any(is_this)));
            }
        }

        Ok(unsets)
    }

    fn is_assigned_before(&self, condition: &Rc<Function>, name: &str, routine: &Rc<Frame>) -> bool {
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let is_assigned =
            |statement: &Statement| matches!(&statement.kind, StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) if is_this(target));

        assigned_before(&routine.environment.function.body, condition, &is_assigned, false) == Some(true)
    }

    fn check_assigned(&mut self, owner: &Expr, name: &str, value: String, passed: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let holder = self.types.of(owner, &frame.environment)?;
        let Some(class) = holder.class.filter(|_| holder.kind != Kind::Opaque) else {
            return Ok(value);
        };
        let Some(property) = self.project.properties(&class)?.into_iter().find(|property| property.name == name) else {
            return Ok(value);
        };
        let Some(hint) = &property.hint else {
            return Ok(value);
        };
        if self.fits(hint, passed, &property.scope)? {
            return Ok(value);
        }
        let fits = self.accepts(hint, passed, &property.scope)?;
        let Some(declared) = hint_name(hint) else {
            return unsupported(at, format_args!("assignment of a value that can fail the union or relative type of {}::${name}", property.scope));
        };
        let problem = |given: &str| format!("Cannot assign {given} to property {}::${name} of type {declared}", property.scope);
        match fits {
            Some(true) => {
                let place = self.slot(frame, "value");
                self.store(&place, &value, at)?;
                let (failed, stored) = (self.next(frame, at), self.next(frame, at));
                self.branch(&format!("{} = Null", self.load(&place)), &failed, &stored, &failed, at)?;
                self.type_error(&problem("null"), frame, at)?;
                self.jump(&stored, &stored, at)?;
                Ok(self.load(&place))
            }
            Some(false) if passed.kind == Kind::Null || self.is_strict(at)? => {
                let Some(given) = given_name(passed) else {
                    return unsupported(
                        at,
                        format_args!("assignment of the type {} to the property {}::${name} of type {declared}", self.type_name(passed), property.scope),
                    );
                };
                self.type_error(&problem(given), frame, at)?;
                Ok(value)
            }
            Some(false) => {
                unsupported(at, format_args!("assignment of the type {} that PHP converts to the type of {}::${name}", self.type_name(passed), property.scope))
            }
            None if self.assumes_fit(passed, hint, &format!("the property {}::${name}", property.scope), at)? => Ok(value),
            None => unsupported(at, format_args!("assignment of a value of an unknown type to the typed property {}::${name}", property.scope)),
        }
    }

    fn type_error(&mut self, message: &str, frame: &Rc<Frame>, at: &At) -> Result<()> {
        self.raise("TypeError", tla::string(message), frame, at)?;

        Ok(())
    }

    fn is_strict(&self, at: &At) -> Result<bool> {
        if &*at.file == PRELUDE_FILE {
            return Ok(true);
        }
        let path = self.project.directory.join(&*at.file);
        let text = std::fs::read_to_string(&path).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;

        Ok(text.split_whitespace().collect::<String>().contains("declare(strict_types=1)"))
    }

    fn type_name(&self, kind: &Type) -> String {
        match (&kind.class, kind.kind) {
            (Some(class), Kind::Object | Kind::Enum | Kind::Throwable) => class.clone(),
            _ => kind.kind.to_string(),
        }
    }

    fn fits(&self, hint: &Hint, passed: &Type, scope: &str) -> Result<bool> {
        Ok(self.accepts(hint, passed, scope)? == Some(true) && (!passed.nullable || self.accepts(hint, &Kind::Null.into(), scope)? == Some(true)))
    }

    fn accepts(&self, hint: &Hint, passed: &Type, scope: &str) -> Result<Option<bool>> {
        if passed.kind == Kind::Never {
            return Ok(Some(true));
        }
        match hint {
            Hint::Nullable(_) if passed.kind == Kind::Null => Ok(Some(true)),
            Hint::Nullable(inner) => self.accepts(inner, passed, scope),
            Hint::Union(members) => {
                let mut result = Some(false);
                for member in members {
                    result = match (result, self.accepts(member, passed, scope)?) {
                        (Some(true), _) | (_, Some(true)) => Some(true),
                        (None, _) | (_, None) => None,
                        _ => Some(false),
                    };
                }
                Ok(result)
            }
            Hint::Name(name) if matches!(name.to_ascii_lowercase().as_str(), "self" | "static") => self.accepts_class(scope, passed),
            Hint::Name(name) => self.accepts_class(name, passed),
            Hint::Object
                if passed.is(&[Kind::Object, Kind::Enum, Kind::Throwable, Kind::Closure, Kind::Promise, Kind::Scope]) || handle_class(passed).is_some() =>
            {
                Ok(Some(true))
            }
            Hint::Object | Hint::Generic(..) | Hint::Shape(_) | Hint::Other => Ok(None),
        }
    }

    fn accepts_class(&self, name: &str, passed: &Type) -> Result<Option<bool>> {
        let declared = self.types.named(name)?;
        let is_value = |kind: &Type| kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Array, Kind::Null]);
        let is_known = name == "mixed" || declared.kind != Kind::Mixed;
        Ok(match () {
            _ if name == "mixed" => Some(true),
            _ if passed.kind == Kind::Null => Some(declared.kind == Kind::Null),
            _ if passed.kind == Kind::Opaque => {
                passed.class.as_deref().filter(|class| *class == name || self.project.is_a(class, name).unwrap_or(false)).map(|_| true)
            }
            _ if passed.is(&[Kind::Mixed, Kind::Ambiguous]) => None,
            _ if passed.kind == Kind::Generator && matches!(name, "Generator" | "Iterator" | "Traversable" | "iterable") => Some(true),
            _ if name == "float" && passed.kind == Kind::Int => Some(true),
            _ if passed.kind == declared.kind && is_known => match (&declared.class, &passed.class) {
                (None, _) => Some(true),
                (Some(expected), None) if passed.kind == Kind::Throwable && expected.eq_ignore_ascii_case("Throwable") => Some(true),
                (Some(expected), Some(actual)) if self.project.is_a(actual, expected)? => Some(true),
                _ => None,
            },
            _ if matches!(&passed.class, Some(actual) if self.project.is_a(actual, name).unwrap_or(false)) => Some(true),
            _ if is_value(passed) || is_known && is_value(&declared) || name == "float" => Some(false),
            _ if handle_class(passed) == Some(name) || passed.is(&[Kind::Promise, Kind::Scope]) && name == PROMISE_INTERFACE => Some(true),
            _ if passed.kind == Kind::Generator && GENERATOR_CLASSES.iter().any(|class| class.eq_ignore_ascii_case(name)) => Some(true),
            _ => None,
        })
    }

    fn check_readonly(&self, owner: &Expr, name: &str, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let Some(class) = self.types.of(owner, &frame.environment)?.class else {
            return Ok(());
        };
        let environment = &frame.environment;
        let in_constructor = environment.function.name == CONSTRUCTOR && environment.function.shape == Shape::Method;
        match self.project.properties(&class)?.into_iter().find(|property| property.name == name) {
            Some(property) if property.is_readonly && !(in_constructor && environment.scope == property.scope) => {
                unsupported(at, "assignment to a readonly property outside the constructor of its class")
            }
            _ => Ok(()),
        }
    }

    fn unknown_call(&self, at: &At, expression: &Expr, frame: &Frame) -> Result<Error> {
        let (origin, action) = self.types.unknown_origin(expression, &frame.environment)?;
        Ok(Error::refused(at, format!("Unsupported call {origin}"), &action))
    }

    fn object(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if kind.kind != Kind::Object || kind.class.is_none() {
            return unsupported(&expression.at, format_args!("object of the type {}", kind.kind));
        }

        self.expression(expression, frame)
    }

    fn operands(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<Vec<String>> {
        let mut last = 0;
        for (index, expression) in expressions.iter().enumerate() {
            if self.breaks(expression, frame) {
                last = index;
            }
        }

        let mut saved = vec![];
        let mut values = vec![];
        for (index, expression) in expressions.iter().enumerate() {
            let value = self.expression(expression, frame)?;
            if index < last && !is_literal(expression) {
                let place = self.slot(frame, "operand");
                self.store(&place, &value, &expression.at)?;
                saved.push((index, place));
            }
            values.push(value);
        }
        for (index, place) in saved {
            values[index] = self.load(&place);
        }

        Ok(values)
    }

    fn assume_array(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<()> {
        for argument in arguments {
            let Node::Unpack(list) = &argument.value.node else { continue };
            let kind = self.types.of(list, &frame.environment)?;
            if kind.kind == Kind::Opaque && kind.class.as_deref() != Some("array") {
                self.assume_safe("the value of the argument unpacking", "the value is an array", "the argument unpacking", &list.at);
            }
        }

        Ok(())
    }

    pub(crate) fn values(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<Vec<String>> {
        self.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
    }

    fn breaks(&mut self, expression: &Expr, frame: &Rc<Frame>) -> bool {
        if self.pure || is_literal(expression) {
            return false;
        }
        let assumed = self.assumed();
        let breaks = self.attempt(frame, &mut |compiler| compiler.expression(expression, frame)).is_none();
        self.forget_assumed(assumed);

        breaks
    }

    fn changes(&mut self, expression: &Expr, frame: &Rc<Frame>) -> bool {
        expression.any(&mut |node| is_write(node)) || self.breaks(expression, frame)
    }

    fn changes_target(&mut self, target: &Expr, frame: &Rc<Frame>) -> bool {
        match &target.node {
            Node::Property { owner, .. } => self.changes(owner, frame),
            Node::Index { array, key } => self.changes_target(array, frame) || key.as_ref().is_some_and(|key| self.changes(key, frame)),
            _ => self.changes(target, frame),
        }
    }

    fn check_dropped(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let is_call = match &expression.node {
            Node::Method { owner, name, .. } => {
                let holder = self.types.of(owner, &frame.environment)?;
                let setter = match holder.class.as_deref() {
                    Some(class) => self.types.is_setter(class, name)?,
                    None => false,
                };
                holder.kind == Kind::Object && !setter
            }
            Node::StaticMethod { class, .. } => is_relative(class),
            _ => false,
        };
        if is_call && self.changes(expression, frame) {
            return self.expression(expression, frame).map(drop);
        }
        let is_change = match &expression.node {
            Node::Invoke { .. } | Node::Yield(_) | Node::YieldFrom(_) => self.changes(expression, frame),
            node => is_write(node),
        };
        if is_change {
            return unsupported(&expression.at, "change in a value that the model does not contain");
        }

        expression.children().into_iter().try_for_each(|child| self.check_dropped(child, frame))
    }

    fn attempt(&mut self, frame: &Rc<Frame>, compile: Continuation<'_, 'a>) -> Option<String> {
        let pure = std::mem::replace(&mut self.pure, true);
        let bindings = frame.bindings.borrow().clone();
        let assumed = self.assumed();
        let result = compile(self).ok().filter(|_| *frame.bindings.borrow() == bindings);
        if result.is_none() {
            self.forget_assumed(assumed);
        }
        self.pure = pure;
        *frame.bindings.borrow_mut() = bindings;

        result
    }

    fn assumed(&self) -> (usize, usize) {
        (self.assumptions.len(), self.unproven.len())
    }

    fn forget_assumed(&mut self, (assumptions, unproven): (usize, usize)) {
        self.assumptions.truncate(assumptions);
        self.unproven.truncate(unproven);
    }

    pub(crate) fn expression_type(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let result = self.types.of(expression, environment);
        if let Node::Binary(
            Operator::Equal
            | Operator::NotEqual
            | Operator::Identical
            | Operator::NotIdentical
            | Operator::Less
            | Operator::LessOrEqual
            | Operator::Greater
            | Operator::GreaterOrEqual,
            left,
            right,
        ) = &expression.node
            && result.as_ref().is_ok_and(Type::is_opaque)
            && is_time(&self.types.of(left, environment)?)
            && is_time(&self.types.of(right, environment)?)
        {
            return Ok(Kind::Bool.into());
        }
        if result.is_ok() {
            if !self.replay {
                return result;
            }
            let effect = |node: &Node| matches!(node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name == "sideEffect");
            let yielded = |node: &Node| matches!(node, Node::Yield(Some(value)) if effect(&value.node));
            return match &expression.node {
                node if effect(node) => Ok(Type::promise(Kind::Mixed)),
                node if yielded(node) => Ok(Kind::Mixed.into()),
                Node::Assign(_, value) if yielded(&value.node) => Ok(Kind::Mixed.into()),
                Node::Variable(name) => {
                    let mut assigned = |node: &Node| {
                        matches!(node, Node::Assign(target, value)
                        if matches!(&target.node, Node::Variable(other) if other == name) && yielded(&value.node))
                    };
                    if environment.function.body.iter().any(|statement| statement.any(&mut assigned)) { Ok(Kind::Mixed.into()) } else { result }
                }
                _ => result,
            };
        }
        match &expression.node {
            Node::Method { owner, name, .. } if result.is_err() && matches!(name.as_str(), "then" | "otherwise" | "always") => {
                if self.expression_type(owner, environment)?.kind == Kind::Promise { Ok(Kind::Promise.into()) } else { result }
            }
            Node::StaticMethod { class, name, arguments } if class == PROMISE => {
                if name == "reject" {
                    return Ok(Kind::Promise.into());
                }
                let Some(first) = arguments.first() else { return result };
                let element = self.expression_type(&first.value, environment)?.element_or_mixed().element_or_mixed();
                match name.as_str() {
                    "all" | "some" => Ok(Type::promise(Type::list(Some(element)))),
                    "any" | "race" => Ok(Type::promise(element)),
                    _ => result,
                }
            }
            Node::Array(items) => {
                let mut element = Type::from(Kind::Never);
                for item in items.iter().flatten() {
                    element = element.join(self.expression_type(&item.value, environment)?);
                }
                Ok(Type::list(Some(element)))
            }
            Node::Yield(Some(value)) => {
                let promise = self.expression_type(value, environment)?;
                if promise.kind == Kind::Promise { Ok(promise.element_or_mixed()) } else { result }
            }
            Node::Binary(
                Operator::Equal
                | Operator::NotEqual
                | Operator::Identical
                | Operator::NotIdentical
                | Operator::Less
                | Operator::LessOrEqual
                | Operator::Greater
                | Operator::GreaterOrEqual,
                left,
                right,
            ) if self.expression_type(left, environment)?.kind == Kind::Int && self.expression_type(right, environment)?.kind == Kind::Int => {
                Ok(Kind::Bool.into())
            }
            _ => result,
        }
    }

    fn truth(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let value = self.expression(expression, frame)?;

        self.truth_of(expression, value, frame)
    }

    fn guess(&mut self, question: &Question, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.pure {
            return self.guess_in_condition(question, frame, at);
        }
        self.chooses = true;
        let reads = if question.lasts && !self.spinning { self.reads(&question.parts, frame)? } else { None };
        let key = reads.map(|reads| self.answer(&question.text, reads, frame));
        let is_known = question.normal.as_ref().map_or(tla::boolean(false).into(), |normal| format!("{normal} /= Opaque"));
        let mut answers: Vec<(String, String)> = question.normal.iter().map(|normal| (format!("{normal} /= Opaque"), normal.clone())).collect();
        if let Some(key) = &key {
            let remembered = format!("{}.remembered", self.state());
            answers.push((format!("{key} \\in DOMAIN {remembered}"), format!("{remembered}[{key}]")));
        }
        if self.looping {
            let rounds = self.rounds.take().unwrap_or_else(|| self.new_rounds(frame));
            self.store(&rounds.asked, &format!("({} \\/ ~({}))", self.load(&rounds.asked), is_known), at)?;
            self.rounds = Some(rounds);
        }
        let next = self.next(frame, at);
        let into = self.slot(frame, "guess");
        let mut fields = vec![
            ("known", tests(&answers)),
            ("answer", answers.iter().rev().fold(tla::boolean(false).into(), |other, (test, answer)| format!("(IF {test} THEN {answer} ELSE {other})"))),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("place", self.choice_place(&question.text, &self.missing_option(&question.parts, &frame.environment)?, at)),
        ];
        fields.extend(key.map(|key| ("key", key)));
        self.finish("choose", fields, &[&next], &next, at)?;

        Ok(self.load(&into))
    }

    fn new_rounds(&mut self, frame: &Frame) -> Rounds {
        Rounds { count: self.slot(frame, "rounds"), asked: self.slot(frame, "asked") }
    }

    fn guess_in_condition(&mut self, question: &Question, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.guesses.is_none() {
            return Err(self.unknown_condition(question.parts[0], &frame.environment)?);
        }
        let text = &question.text;
        let reads = if question.lasts { self.reads(&question.parts, frame)? } else { None };
        let key = reads.as_ref().map(|reads| format!("{text} {}", reads.captured.join(" ")));
        let same = self.guesses.as_ref().and_then(|guesses| guesses.iter().position(|guess| key.is_some() && guess.key == key));
        let position = if let Some(index) = same {
            index + 1
        } else {
            let is_shared = reads.as_ref().is_some_and(|reads| reads.captured.is_empty());
            let lasts = is_shared || self.decides && reads.is_some();
            let answer = match reads {
                Some(reads) if is_shared => self.shared_answer(text, reads, frame),
                reads => self.new_answer((SHARED, format!("{text} {}", self.answers.len())), reads.unwrap_or_default()),
            };
            let guess = tla::record(&[
                ("name", tla::string(&answer)),
                ("shared", tla::boolean(is_shared).into()),
                ("lasts", tla::boolean(lasts).into()),
                ("place", self.choice_place(text, &self.missing_option(&question.parts, &frame.environment)?, at)),
            ]);
            let guesses = self.guesses.get_or_insert_default();
            guesses.push(Guess { key, text: guess });
            guesses.len()
        };

        Ok(match &question.normal {
            Some(normal) => format!("(IF {normal} /= Opaque THEN {normal} ELSE guess[{position}])"),
            None => format!("guess[{position}]"),
        })
    }

    fn answer(&mut self, text: &str, reads: Reads, frame: &Frame) -> String {
        if reads.variables.is_empty() {
            return format!("<<0, {}>>", tla::string(&self.shared_answer(text, reads, frame)));
        }
        let key = (frame.routine, format!("{text} {}", reads.variables.join(" ")));

        format!("<<c, {}>>", tla::string(&self.new_answer(key, reads)))
    }

    fn shared_answer(&mut self, text: &str, reads: Reads, frame: &Frame) -> String {
        self.new_answer((SHARED, format!("{} {text}", frame.environment.scope)), reads)
    }

    fn new_answer(&mut self, key: (usize, String), reads: Reads) -> String {
        let name = format!("answer{}", self.answers.len() + 1);

        self.answers.entry(key).or_insert(Answer { name, reads }).name.clone()
    }

    fn reads(&self, parts: &[&Expr], frame: &Rc<Frame>) -> Result<Option<Reads>> {
        let mut reads = Reads::default();
        let mut pending: Vec<(&Expr, bool)> = parts.iter().map(|part| (*part, false)).collect();
        while let Some((part, is_owner)) = pending.pop() {
            if matches!(part.node, Node::Variable(_) | Node::Property { .. }) {
                let kind = self.types.of(part, &frame.environment)?;
                let is_known_object = kind.kind == Kind::Object && kind.class.as_ref().is_some_and(|class| self.project.is_own(class));
                let is_fixed = kind.kind == Kind::Throwable || api::info::is_fixed(&kind);
                if !kind.is_held() && !is_fixed && !(is_owner && is_known_object) {
                    return Ok(None);
                }
                reads.objects |= !kind.is_scalar() && !is_known_object && !is_fixed;
            }
            let is_same = match &part.node {
                Node::Variable(name) => self.reads_variable(name, frame, &mut reads),
                node if getters::is_read(node) => true,
                Node::Property { owner, name, .. } => {
                    reads.properties.push(name.clone());
                    api::info::keeps_its_value(&self.types.of(owner, &frame.environment)?, name)
                        && self.types.hooked_read(&part.at, owner, name, &frame.environment)?.is_none()
                }
                Node::Method { owner, name, .. } => api::info::is_getter(&self.types.of(owner, &frame.environment)?, name),
                Node::StaticMethod { class, name, .. } => class == WORKFLOW && name == "getInfo",
                Node::Function { name, fallback, .. } => {
                    let name = fallback.as_deref().unwrap_or(name);
                    is_described_function(name) && !CHANGING_FUNCTIONS.contains(&name)
                }
                Node::Index { key, .. } => key.as_ref().is_some_and(|key| is_constant(key)),
                Node::Interpolated(_)
                | Node::Float(_)
                | Node::Binary(..)
                | Node::Not(_)
                | Node::Cast(..)
                | Node::Empty(_)
                | Node::Isset(_)
                | Node::InstanceOf(..) => true,
                Node::Negate(_) => true,
                _ => is_constant(part),
            };
            if !is_same {
                return Ok(None);
            }
            pending.extend(part.children().into_iter().map(|child| (child, matches!(part.node, Node::Property { .. }))));
        }

        Ok(Some(reads))
    }

    fn reads_variable(&self, name: &str, frame: &Rc<Frame>, reads: &mut Reads) -> bool {
        if name == "this" && frame.environment.class == self.workflow {
            return true;
        }
        if let Some(value) = Self::binding(name, frame) {
            let is_captured = self.pure
                && value.strip_prefix("closure.").is_some_and(|value| value.chars().all(|symbol| symbol.is_ascii_alphanumeric() || "_.".contains(symbol)));
            reads.captured.push(value);
            return is_captured;
        }
        let function = &frame.environment.function;
        let is_shared = function.refers(name)
            || function.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Closure(inner) if inner.refers(name))));
        let Some(place) = self.place(name, frame).filter(|place| !is_shared && place.is_own()) else {
            return false;
        };
        reads.variables.push(place.slot);

        true
    }

    fn passed_to_unknown_code(&mut self, operands: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        self.note_call(operands, frame)?;

        self.opaque(operands, frame)
    }

    fn note_call(&mut self, operands: &[&Expr], frame: &Rc<Frame>) -> Result<()> {
        let mut is_changeable = false;
        let mut gets_known_object = false;
        for operand in operands {
            let kind = self.types.of(operand, &frame.environment)?;
            is_changeable |= !kind.is_scalar();
            gets_known_object |= kind.may_hold_known_object();
        }
        self.leaks |= gets_known_object;
        if is_changeable {
            self.calls.push(Call { block: self.block.clone(), gets_known_object });
        }

        Ok(())
    }

    fn stale_after(&self, gets_known_object: bool) -> String {
        let stale = self.answers.values().filter(|answer| answer.reads.objects || gets_known_object && !answer.reads.properties.is_empty());

        tla::set(stale.map(|answer| tla::string(&answer.name)))
    }

    pub fn forgotten_by_conditions(&self) -> String {
        self.stale_after(true)
    }

    pub fn check_unknown_writes(&self) -> Result<()> {
        match &self.unknown_write {
            Some(at) if self.leaks => unsupported(at, "write to an object that can be an object of the workflow"),
            _ => Ok(()),
        }
    }

    pub fn forget_answers(&mut self) {
        if !self.chooses {
            let field = format!(", forgets |-> {FORGOTTEN_BY_CONDITIONS}");
            for block in self.blocks.values_mut() {
                block.steps.iter_mut().chain(block.exit.iter_mut().map(|(_, value)| value)).for_each(|text| *text = text.replace(&field, ""));
            }
            return;
        }
        for (block, gets_known_object) in std::mem::take(&mut self.calls).into_iter().filter_map(|call| Some((call.block?, call.gets_known_object))) {
            let names = self.stale_after(gets_known_object);
            let forgets = &mut self.blocks[&block].forgets;
            if gets_known_object || forgets.is_none() {
                *forgets = Some(names);
            }
        }
        for write in &self.writes {
            let stale = |((routine, _), answer): &(&(usize, String), &Answer)| match &write.target {
                Written::Slot(slot) => *routine == write.routine && answer.reads.variables.contains(slot),
                Written::Property(name) => answer.reads.properties.contains(name),
            };
            let names: Vec<_> = self.answers.iter().filter(stale).map(|(_, answer)| tla::string(&answer.name)).collect();
            if !names.is_empty() {
                let step = &mut self.blocks[&write.block].steps[write.step];
                let (name, value) = step.split_once(" == ").unwrap_or_default();
                *step = format!("{name} == Forget({value}, {{{}}})", names.join(", "));
            }
        }
    }

    pub fn mark_unproven(&mut self) -> bool {
        let unproven = std::mem::take(&mut self.unproven);
        for (block, assumption) in &unproven {
            let names = block.as_ref().map_or_else(|| self.routines.iter().map(|routine| routine.entry.clone()).collect(), |name| vec![name.clone()]);
            for name in names {
                let block = &mut self.blocks[&name];
                block.append(&format!("Assume({}, {})", block.state, tla::string(assumption)));
            }
        }

        !unproven.is_empty()
    }

    fn shown<'p>(&'p self, at: &'p At) -> &'p At {
        self.library_call.as_ref().filter(|_| &*at.file == PRELUDE_FILE).unwrap_or(at)
    }

    pub(crate) fn choice_place(&mut self, text: &str, missing: &Missing, at: &At) -> String {
        let at = self.shown(at).clone();
        let place = format!("<<{}, {}, {}>>", tla::string(&at.file), at.line, tla::string(text));
        if let Some(sites) = &mut self.sites {
            sites.note(place, missing.site.clone());
        }

        tla::record(&[("condition", tla::string(text)), ("file", tla::string(&at.file)), ("line", at.line.to_string()), ("give", tla::string(&missing.give))])
    }

    pub(crate) fn missing_option(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Result<Missing> {
        Ok(Missing { give: self.option_to_give(expressions, environment)?, site: self.site_of(expressions, environment) })
    }

    pub(crate) fn site_of(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Option<Site> {
        self.sites.as_ref().map(|_| Site::new(expressions, environment))
    }

    fn option_to_give(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Result<String> {
        let mut parts = vec![];
        for expression in expressions {
            expression.walk(&mut |part| parts.push(part));
        }
        for part in parts {
            if let Some(name) = self.types.operation_name(part, environment)? {
                return Ok(format!("the option \"results\": {{{}: [<result>]}}", tla::string(&name)));
            }
            if let Node::Variable(name) = &part.node
                && self
                    .main
                    .as_ref()
                    .is_some_and(|main| Rc::ptr_eq(main, &environment.function) && main.parameters.iter().any(|parameter| parameter.name == *name))
            {
                return Ok(format!("the option \"arguments\" with a value of ${name}"));
            }
        }

        Ok("the option \"arguments\", \"results\", \"signals\" or \"updates\" that sets this data".into())
    }

    fn normal_answer(&mut self, condition: &Expr, frame: &Rc<Frame>) -> Option<String> {
        match &condition.node {
            Node::Function { name, fallback, arguments } if fallback.as_deref().unwrap_or(name) == "is_null" => {
                comparison(Operator::Identical, &self.normal_value(&arguments.first()?.value, frame)?, NULL)
            }
            Node::Binary(operator, left, right) if *operator != Operator::Coalesce => {
                let (operator, value, other) = if is_constant(right) { (*operator, left, right) } else { (mirrored(*operator), right, left) };
                if !is_constant(other) {
                    return None;
                }
                comparison(operator, &self.normal_value(value, frame)?, &self.normal_value(other, frame)?)
            }
            _ => Some(format!("KnownTruth({})", self.normal_value(condition, frame)?)),
        }
    }

    fn normal_value(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let value = match &expression.node {
            Node::Binary(Operator::Coalesce, left, right) => return self.coalesced(left, right, frame),
            Node::Variable(_) | Node::Property { .. } => self.attempt(frame, &mut |compiler| compiler.quiet(expression, frame))?,
            node if getters::is_read(node) => self.attempt(frame, &mut |compiler| compiler.expression(expression, frame))?,
            _ if is_constant(expression) => self.attempt(frame, &mut |compiler| compiler.expression(expression, frame))?,
            _ => return None,
        };

        Some(value).filter(|value| value != OPAQUE)
    }

    fn coalesced(&mut self, left: &Expr, right: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let (left, right) = (self.normal_value(left, frame)?, self.normal_value(right, frame)?);

        Some(format!("(IF {left} /= Null THEN {left} ELSE {right})"))
    }

    fn operand_text(&self, expression: &Expr) -> String {
        let text = self.source_text(expression);
        let is_whole = is_constant(expression)
            || matches!(expression.node, Node::Variable(_) | Node::Property { .. } | Node::Index { .. } | Node::Method { .. } | Node::Function { .. });

        if is_whole { text } else { format!("({text})") }
    }

    pub(crate) fn source_text(&self, expression: &Expr) -> String {
        if let Node::Binary(Operator::Identical, left, _) = &expression.node
            && left.at.span == expression.at.span
        {
            return format!("{} === null", self.source_text(left));
        }
        let at = self.shown(&expression.at);
        let source = std::fs::read(self.project.directory.join(&*at.file)).unwrap_or_default();
        let span = at.span.start as usize..at.span.end as usize;

        without_line_breaks(&String::from_utf8_lossy(source.get(span).unwrap_or_default()))
    }

    fn called_function(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<Option<Rc<Function>>> {
        let Node::Invoke { callee, .. } = &expression.node else { return Ok(None) };

        Ok(self.types.of(callee, &frame.environment)?.closure().filter(|_| &*expression.at.file == PRELUDE_FILE).map(|closure| closure.function.clone()))
    }

    fn has_unknown<'e>(&self, expressions: impl IntoIterator<Item = &'e Expr>, frame: &Rc<Frame>) -> Result<bool> {
        for expression in expressions {
            if self.types.of(expression, &frame.environment)?.is_opaque() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn truth_of(&mut self, expression: &Expr, value: String, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.expression_type(expression, &frame.environment)?;

        Ok(match kind.kind {
            Kind::Bool if kind.nullable => format!("({value} = TRUE)"),
            Kind::Bool => value,
            Kind::Int => format!("({value} \\notin {{0, Null}})"),
            Kind::String => format!("({value} \\notin {{\"\", \"0\", Null}})"),
            Kind::Array => format!("({value} \\notin {{<<>>, Null}})"),
            Kind::Null => tla::boolean(false).into(),
            Kind::Object
            | Kind::Enum
            | Kind::Throwable
            | Kind::Promise
            | Kind::Scope
            | Kind::Closure
            | Kind::Deferred
            | Kind::Child
            | Kind::External
            | Kind::NexusHandle => {
                format!("({value} /= Null)")
            }
            Kind::Mixed => format!("Truth({value})"),
            Kind::Opaque => {
                let callback = self.called_function(expression, frame)?;
                let asked = callback.as_deref().and_then(single_return).unwrap_or(expression);
                let normal = self.normal_answer(expression, frame);
                return self.guess(&Question { text: self.source_text(asked), parts: vec![expression], normal, lasts: true }, frame, &asked.at);
            }
            other => return Err(Error::at(&expression.at, format!("The condition uses the type {other}"))),
        })
    }

    pub(crate) fn expression(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(at)) };
        let kind = self.expression_type(expression, &frame.environment)?;
        if kind.kind == Kind::Child && kind.options.is_built && matches!(expression.node, Node::Method { .. } | Node::StaticMethod { .. }) {
            return self.foreign_child(expression, &kind, frame);
        }
        self.assume_whole_input(expression, &kind);
        if kind.is_static() && !matches!(expression.node, Node::Assign(..)) {
            self.static_value(expression, frame)?;
            return Ok(kind.class.as_ref().filter(|_| kind.kind == Kind::Activity).map_or(NULL.into(), |class| tla::string(class)));
        }

        match &expression.node {
            Node::Float(number) => {
                self.assume_unknown(&format!("the float {number}"), at);
                Ok(OPAQUE.into())
            }
            Node::ClassConstant { name, .. } if kind.is_opaque() => {
                self.assume_unknown(&format!("the value of the constant {name}"), at);
                Ok(OPAQUE.into())
            }
            Node::StaticVariable(name) => {
                self.assume_unknown(&format!("the value of the static variable ${name}"), at);
                Ok(OPAQUE.into())
            }
            Node::StaticProperty { class, name } if kind.is_opaque() => {
                let shared = self.types.shared_property(at, class, name, &frame.environment)?;
                let reason = shared.map(|(_, reason)| format!(" ({reason})")).unwrap_or_default();
                self.assume_unknown(&format!("the value of the static property ${name}{reason}"), at);
                Ok(OPAQUE.into())
            }
            Node::Clone(value) if kind.kind == Kind::Object => {
                self.writable(at)?;
                let value = self.expression(value, frame)?;
                let id = self.slot(frame, "object");
                self.call_into("clone", vec![("object", value)], &id, frame, at)?;
                if let Some(class) = kind.class.as_ref()
                    && let Some(hook) = self.project.method(class, "__clone")?
                {
                    self.inline_method(class, &hook, self.load(&id), &[], frame, at)?;
                }
                Ok(self.load(&id))
            }
            Node::Clone(value) => {
                self.assume_unknown("the value of the clone", at);
                self.opaque(&[value], frame)
            }
            Node::Null | Node::Bool(_) | Node::Int(_) | Node::String(_) | Node::ClassConstant { .. } => {
                self.constant(expression, frame.environment.constant_scope(expression))
            }
            Node::StaticProperty { class, name } => {
                let value = self.types.static_property(at, class, name, &frame.environment)?;
                if tla::outside_the_model(&value).is_some() {
                    return Err(outside_the_range(at));
                }
                Ok(tla::literal(&value))
            }
            Node::ClassOf(value) => self.opaque(&[value], frame),
            Node::Interpolated(parts) => self.interpolated(parts, frame),
            Node::Array(_) if kind.kind == Kind::Opaque => self.opaque(&expression.children(), frame),
            Node::Array(items) => self.array(items, frame, at),
            Node::Variable(name) if holds_generator(&kind) && !is_read_once(&frame.environment.function, name) => unsupported(at, TWO_GENERATOR_USES),
            Node::Variable(name) => self.read(name, frame, at),
            Node::Property { .. } if holds_generator(&kind) => unsupported(at, TWO_GENERATOR_USES),
            Node::Assign(target, value) => self.assignment(target, value, frame),
            Node::Compound(operator, target, value) => self.compound(*operator, target, value, &kind, frame),
            Node::Increment { target, .. } if self.changes_target(target, frame) => unsupported(at, "change in the target of an assignment"),
            Node::Increment { target, step, prefix } => {
                let counted = self.expression_type(target, &frame.environment)?;
                let is_static = matches!(target.node, Node::StaticVariable(_));
                if is_static {
                    self.assume_safe("the static value", "the value is a number", "the change of the static value", at);
                }
                let is_unknown_number = is_static || counted.kind == Kind::Opaque && matches!(counted.class.as_deref(), Some("int" | "float"));
                if counted.is_text_or_unknown() && !is_static {
                    self.assume_unknown("the value of the increment", at);
                    if counted.kind == Kind::Opaque {
                        self.assume_safe("the type of the value of the increment", "the increment raises no PHP error", "the increment", at);
                    }
                }
                let is_text = counted.is_text_or_unknown();
                if counted.nullable && is_unknown_number || counted.kind != Kind::Int && !is_unknown_number && !is_text {
                    return unsupported(at, "increment of a value that is not an int");
                }
                let old = self.expression(target, frame)?;
                if is_unknown_number || is_text {
                    self.assign(target, OPAQUE.into(), &kind, frame)?;
                    return Ok(old);
                }
                let number = if counted.nullable { format!("Number({old})") } else { old.clone() };
                let changed = format!("Plus({number}, {step}, {})", range_message(at));
                let keeps_null = counted.nullable && *step < 0;
                let value = if keeps_null { format!("(IF {old} = Null THEN Null ELSE {changed})") } else { changed };
                self.assign(target, value, &if keeps_null { Type::from(Kind::Int).or_null() } else { Kind::Int.into() }, frame)?;
                if *prefix { self.expression(target, frame) } else { Ok(old) }
            }
            Node::Property { owner, name, nullsafe } => self.property(owner, name, *nullsafe, &kind, false, frame),
            Node::Index { .. } if let Some(value) = api::info::read(self, expression, frame)? => Ok(value),
            Node::Index { array, key } => match key {
                Some(key) if !kind.is_opaque() => {
                    let values = self.operands(&[array, key], frame)?;
                    Ok(format!("Get({}, {})", values[0], self.key(key, &values[1], frame)?))
                }
                Some(key) => self.opaque(&[array, key], frame),
                None => self.opaque(&[array], frame),
            },
            Node::Yield(value) => self.suspend(value.as_deref(), frame, at),
            Node::YieldFrom(value) => self.delegate(value, false, frame),
            Node::Binary(operator @ (Operator::And | Operator::Or), left, right) => self.logical(left, right, *operator == Operator::And, frame, at),
            Node::Binary(Operator::Coalesce, left, right) => self.coalesce(left, right, frame, at),
            Node::Binary(Operator::Xor, left, right) => {
                let values = self.operands(&[left, right], frame)?;
                if kind.is_opaque() {
                    return Ok(OPAQUE.into());
                }
                Ok(format!("({} /= {})", self.truth_of(left, values[0].clone(), frame)?, self.truth_of(right, values[1].clone(), frame)?))
            }
            Node::Binary(operator, ..) if let Some((value, class)) = self.types.class_test(expression, &frame.environment)? => {
                let test = self.is_exactly(value, &class, frame, at)?;
                Ok(if matches!(operator, Operator::NotEqual | Operator::NotIdentical) { format!("~{test}") } else { test })
            }
            Node::Binary(Operator::InstanceOf, value, class) if !kind.is_opaque() => match self.types.class_text(class, &frame.environment) {
                Ok(class) => self.instance_of(value, class.trim_start_matches('\\'), frame),
                Err(_) => self.instance_of_named(value, class, frame),
            },
            Node::Binary(operator, left, right) => {
                if let Ok(value) = self.project.evaluate(expression, frame.environment.constant_scope(expression)) {
                    if tla::outside_the_model(&value).is_some() {
                        return Err(outside_the_range(at));
                    }
                    if *operator == Operator::Divide {
                        return Ok(tla::literal(&value));
                    }
                }
                self.binary(*operator, left, right, &kind, frame, at)
            }
            Node::Negate(operand) => {
                self.assume_unknown_operation(Operator::Subtract, operand, operand, frame, at)?;
                let value = self.expression(operand, frame)?;
                self.assume_numbers("-", &[operand], frame, at)?;
                Ok(if kind.is_opaque() { OPAQUE.into() } else { format!("(-Number({value}))") })
            }
            Node::Not(value) => Ok(format!("~{}", self.truth(value, frame)?)),
            Node::Empty(value) => {
                let read = self.quiet(value, frame)?;
                Ok(format!("~{}", self.truth_of(value, read, frame)?))
            }
            Node::Cast(Cast::Bool, value) => self.truth(value, frame),
            Node::Cast(cast, value) => self.cast(*cast, value, frame),
            Node::Isset(values) => self.isset(values, frame),
            Node::InstanceOf(value, _) if kind.is_opaque() => {
                self.assume_unknown("the class of the value", at);
                self.opaque(&[value], frame)
            }
            Node::InstanceOf(value, class) => self.instance_of(value, class, frame),
            Node::Ternary { condition, then, otherwise } => self.ternary(condition, then, otherwise, frame, at),
            Node::Match { .. } if self.pure && expression.any(&mut |node| is_write(node)) => unsupported(at, "effect in a condition"),
            Node::Match { subject, arms, default } => {
                let whole = if self.pure { None } else { self.attempt(frame, &mut |compiler| compiler.expression(expression, frame)) };
                whole.map_or_else(|| self.choice(subject, arms, default.as_deref(), frame, at), Ok)
            }
            Node::Throw(error) => {
                if let Node::New { class, .. } = &error.node {
                    self.locate("CompleteWorkflow", short_name(class), at);
                    if self.project.is_a(class, "Error")? {
                        self.locate(PHP_ERROR, short_name(class), at);
                    }
                }
                if self.types.of(error, &frame.environment)?.is_opaque() {
                    let (origin, action) = self.types.unknown_origin(error, &frame.environment)?;
                    return Err(Error::refused(at, format!("Unsupported throw {origin}"), &action));
                }
                let failure = self.expression(error, frame)?;
                failures::thrown(self, error, &failure, frame)?;
                if frame.environment.class == SAGA {
                    self.compensates = true;
                    self.add_field("uncompensated", tla::boolean(false));
                    let left = self.read("i", frame, at)?;
                    self.step(&format!("[{} EXCEPT !.uncompensated = @ \\/ {left} > 0]", self.state()), at)?;
                }
                self.throw(failure, frame, at)?;
                Ok(NULL.into())
            }
            Node::Closure(function) => {
                self.writable(at)?;
                if function.is_static && mentions_this(function) {
                    return unsupported(at, "$this in a static closure");
                }
                self.closure(function, frame, at)
            }
            Node::New { class, arguments } => self.create(class, arguments, &kind, frame, at),
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, &kind, frame),
            Node::MethodReference { owner, .. } => {
                let owner = self.object(owner, frame)?;
                self.method_closure(&kind, owner, at)
            }
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, &kind, frame),
            Node::Function { name, fallback, arguments } => {
                let name = self.project.function(at, name, fallback.as_deref())?;
                self.function(&name, arguments, &kind, frame, at)
            }
            Node::Invoke { callee, arguments } => {
                let is_yielded = std::ptr::eq(self.yielded, expression);
                self.invoke(callee, arguments, is_yielded, frame, at)
            }
            Node::Unknown(value) => {
                self.assume_unknown(value, at);
                Ok(OPAQUE.into())
            }
            Node::Exit => Err(process_exit::refusal(at)),
            Node::Unsupported(reason) => unsupported(at, reason),
            Node::Unpack(_) => unsupported(at, "argument unpacking"),
            Node::Reference { variable, .. } => self.expression(variable, frame),
        }
    }

    fn interpolated(&mut self, parts: &[Part], frame: &Rc<Frame>) -> Result<String> {
        let dynamic: Vec<_> = parts
            .iter()
            .filter_map(|part| match part {
                Part::Value(value) => Some(value),
                Part::Text(_) => None,
            })
            .collect();
        let mut is_unknown = false;
        for value in &dynamic {
            is_unknown |= self.takes_unknown_text(value, frame)?;
        }
        if is_unknown {
            return self.opaque(&dynamic, frame);
        }
        let mut values = self.operands(&dynamic, frame)?.into_iter();
        let mut result = vec![];
        for part in parts {
            result.push(match part {
                Part::Text(text) => tla::string(text),
                Part::Value(value) => {
                    let kind = self.types.of(value, &frame.environment)?;
                    text(values.next().unwrap_or_default(), &kind, &value.at)?
                }
            });
        }

        Ok(concatenate(&result))
    }

    fn cast(&mut self, cast: Cast, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if matches!(cast, Cast::String) && self.takes_unknown_text(expression, frame)? {
            return self.opaque(&[expression], frame);
        }
        let value = self.expression(expression, frame)?;
        if cast == Cast::Float {
            self.assume_unknown("the float of the conversion", &expression.at);
            return Ok(OPAQUE.into());
        }

        match cast {
            Cast::Array if kind.kind == Kind::Array => Ok(format!("Container({value})")),
            Cast::Array if kind.kind == Kind::Null => Ok(tla::sequence([])),
            Cast::Array if kind.is(&[Kind::Int, Kind::String, Kind::Bool]) => {
                let single = tla::sequence([tla::entry("0", &value)]);
                Ok(if kind.nullable { format!("(IF {value} = Null THEN <<>> ELSE {single})") } else { single })
            }
            Cast::Array if kind.kind != Kind::Opaque || self.types.is_unknown(&kind)? => {
                unsupported(&expression.at, format_args!("conversion of the type {} to an array", kind.kind))
            }
            Cast::Int if kind.kind == Kind::String && !self.types.converts_to_integer(expression, &frame.environment) => {
                self.assume_unknown("the integer of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ if kind.is_opaque() => Ok(OPAQUE.into()),
            Cast::String => text(value, &kind, &expression.at),
            _ if cast == Cast::Object && kind.kind == Kind::Object => Ok(value),
            _ if cast == Cast::Object => {
                self.assume_unknown("the object of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ if kind.is(&[Kind::Int, Kind::Bool, Kind::String, Kind::Null]) => {
                let number = match kind.kind {
                    Kind::Bool => format!("(IF {value} THEN 1 ELSE 0)"),
                    Kind::String => format!("ToInteger({value})"),
                    Kind::Null => "0".into(),
                    _ => value.clone(),
                };
                Ok(if kind.nullable { format!("(IF {value} = Null THEN 0 ELSE {number})") } else { number })
            }
            Cast::Int if kind.kind == Kind::Mixed => {
                self.assume_unknown("the integer of the conversion", &expression.at);
                Ok(OPAQUE.into())
            }
            _ => unsupported(&expression.at, format_args!("conversion of the type {} to an integer", kind.kind)),
        }
    }

    fn array(&mut self, items: &[Option<Item>], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let keyed = items.iter().flatten().filter(|item| item.key.is_some()).count();
        if keyed != 0 && keyed != items.len() {
            return unsupported(at, "array with implicit and explicit keys");
        }
        let is_late = |item: &Item| item.key.as_ref().is_some_and(|key| matches!(key.node, Node::Variable(_)));
        let ordered: Vec<_> = items
            .iter()
            .flatten()
            .flat_map(|item| match &item.key {
                Some(key) if is_late(item) => vec![&item.value, key],
                _ => item.key.iter().chain([&item.value]).collect(),
            })
            .collect();
        let mut values = self.operands(&ordered, frame)?;
        for (index, item) in items.iter().flatten().enumerate() {
            if is_late(item) {
                values.swap(2 * index, 2 * index + 1);
            }
        }
        let expressions: Vec<_> = items.iter().flatten().flat_map(|item| item.key.iter().chain([&item.value])).collect();
        if keyed != 0 {
            for index in (0..values.len()).step_by(2) {
                values[index] = self.key(expressions[index], &values[index], frame)?;
            }
        }

        Ok(match keyed {
            0 => tla::sequence(values.iter().enumerate().map(|(key, value)| tla::entry(&key.to_string(), value))),
            _ => values.chunks(2).fold(tla::sequence([]), |array, pair| format!("Put({array}, {}, {})", pair[0], pair[1])),
        })
    }

    fn key(&self, expression: &Expr, value: &str, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;

        Ok(match &expression.node {
            Node::String(text) if tla::outside_the_model(&tla::integer_key(text)).is_some() => return Err(outside_the_range(&expression.at)),
            Node::String(text) => tla::key(text),
            _ if kind.kind == Kind::Enum => return unsupported(&expression.at, "enum as an array key"),
            _ if kind.kind == Kind::Object => return unsupported(&expression.at, "object as an array key"),
            _ if kind.kind == Kind::Int && !kind.nullable => value.into(),
            _ if kind.nullable || matches!(kind.kind, Kind::Null | Kind::Mixed) => format!("Key(IF {value} = Null THEN \"\" ELSE {value})"),
            _ => format!("Key({value})"),
        })
    }

    fn assignment(&mut self, target: &Expr, value: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.expression_type(value, &frame.environment)?;
        if kind.is_static() && !matches!(target.node, Node::Index { .. }) && self.types.of(target, &frame.environment)?.is_static() {
            self.static_value(value, frame)?;
            return Ok(NULL.into());
        }
        let early = self.changes(value, frame) || self.changes(target, frame);
        let resolved = self.target(target, early, frame)?;
        let origin = self.origin(value, &kind);
        self.follow_input(value);
        self.follow_input(target);
        let value = self.expression(value, frame)?;
        if kind.kind == Kind::Never {
            return Ok(value);
        }
        self.write_target(&resolved, value.clone(), &kind, frame)?;
        match &target.node {
            Node::Variable(name) => {
                self.variables.insert(name.clone(), origin);
            }
            Node::Property { owner, name, .. } if is_this(owner) => self.record_origin(format!("{PROPERTY_ORIGIN}{name}"), origin),
            _ => {}
        }

        if matches!(target.node, Node::Variable(_)) { self.expression(target, frame) } else { Ok(value) }
    }

    fn origin(&self, expression: &Expr, kind: &Type) -> Vec<String> {
        if !kind.is_opaque() {
            return vec![];
        }
        match &expression.node {
            Node::Variable(name) => self.variables.get(name).cloned().unwrap_or_default(),
            Node::Property { owner, name, .. } if is_this(owner) => self.origins.get(&format!("{PROPERTY_ORIGIN}{name}")).cloned().unwrap_or_default(),
            _ => vec![self.source_place(&expression.at)],
        }
    }

    fn source_place(&self, at: &At) -> String {
        let file = at.file.rsplit('/').next().unwrap_or_default();
        let source = std::fs::read_to_string(self.project.directory.join(&*at.file)).unwrap_or_default();
        match source.lines().nth(at.line.saturating_sub(1) as usize).map(str::trim) {
            Some(line) => format!("`{line}` in {file}:{}", at.line),
            None => format!("{file}:{}", at.line),
        }
    }

    fn record_origin(&mut self, key: String, origin: Vec<String>) {
        let places = self.origins.entry(key).or_default();
        for place in origin {
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }

    fn compound(&mut self, operator: Operator, target: &Expr, value: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        if self.changes_target(target, frame) {
            return unsupported(&target.at, "change in the target of an assignment");
        }
        let at = &target.at;
        let early = self.changes(value, frame);
        let resolved = self.target(target, early, frame)?;
        let result = match operator {
            Operator::Coalesce if self.types.of(target, &frame.environment)?.is_opaque() => self.coalesce(target, value, frame, at)?,
            Operator::Coalesce => {
                let current = match &resolved {
                    Target::Plain(expression) => self.quiet(expression, frame)?,
                    Target::Element(..) => {
                        self.check_quiet_element(target, frame)?;
                        self.read_target(&resolved, frame)?
                    }
                };
                self.otherwise(current, value, frame, at)?
            }
            _ => {
                let right = self.expression(value, frame)?;
                let left = self.read_target(&resolved, frame)?;
                if operator == Operator::Concat && kind.is_opaque() {
                    self.takes_unknown_text(value, frame)?;
                }
                let values = self.guarded(operator, target, value, vec![left, right], frame, at)?;
                if is_arithmetic(operator) {
                    self.assume_numbers(symbol(operator), &[target, value], frame, at)?;
                }
                if kind.is_opaque() {
                    self.assume_unknown_operation(operator, target, value, frame, at)?;
                    OPAQUE.into()
                } else {
                    self.operate(operator, target, value, values, frame, at)?
                }
            }
        };
        self.write_target(&resolved, result, kind, frame)?;

        self.read_target(&resolved, frame)
    }

    fn quiet(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let Node::Property { owner, name, nullsafe } = &expression.node else {
            self.check_quiet_element(expression, frame)?;
            return self.expression(expression, frame);
        };
        let kind = self.expression_type(expression, &frame.environment)?;

        self.property(owner, name, *nullsafe, &kind, true, frame)
    }

    fn property(&mut self, owner: &Expr, name: &str, nullsafe: bool, kind: &Type, quiet: bool, frame: &Rc<Frame>) -> Result<String> {
        if !nullsafe && let Some(read) = self.types.hooked_read(&owner.at, owner, name, &frame.environment)? {
            return self.expression(&read, frame);
        }
        let holder = self.types.receiver(owner, &Member::Property(name), &frame.environment)?;
        if let Some(name) = api::info::type_name(self, &holder, name)? {
            self.expression(owner, frame)?;
            return Ok(tla::string(&name));
        }
        if holder.is_opaque() {
            return self.opaque(&[owner], frame);
        }
        if holder.kind == Kind::Throwable && !kind.is_opaque() {
            return Ok(format!("{}.{}", self.expression(owner, frame)?, tla::identifier(name)));
        }
        if holder.kind == Kind::Promise {
            self.assume_unknown(&format!("the value of the property ${name} of a promise"), &owner.at);
            return self.opaque(&[owner], frame);
        }
        if nullsafe && holder.kind == Kind::Null {
            return self.expression(owner, frame);
        }
        if holder.kind == Kind::Enum {
            let value = self.expression(owner, frame)?;
            return match nullsafe {
                true => Ok(format!("(IF {value} = Null THEN Null ELSE Get({value}, {}))", tla::key(name))),
                false if holder.nullable => Ok(not_null(&value, &format!("Get({value}, {})", tla::key(name)), &owner.at)),
                false => Ok(format!("Get({value}, {})", tla::key(name))),
            };
        }
        for class in holder.class.iter().chain(&holder.classes) {
            if let Some((unset, _, shape)) = self.unset.iter().find(|(other, field, _)| field == name && self.related(other, class)) {
                let reason = format!("Unsupported read of the property {unset}::${name} that the JSON value does not set");
                return Err(Error::refused(&owner.at, reason, &Action::Give(shape)));
            }
            self.read.push((class.clone(), name.into(), owner.at.clone()));
            self.types.reads.note(name);
        }
        let mut id = if holder.classes.is_empty() { self.object(owner, frame)? } else { self.expression(owner, frame)? };
        let field = tla::identifier(name);
        let mut value = format!("{}.heap[{id}.object].{field}", self.state());
        let mut declarings = vec![];
        for class in holder.class.iter().chain(&holder.classes) {
            if let Some(declaring) = self.uninitialized(class, name, frame)?
                && !declarings.contains(&declaring)
            {
                declarings.push(declaring);
            }
        }
        let declaring = match declarings.as_slice() {
            [] => None,
            [declaring] => Some(declaring.clone()),
            _ => {
                return unsupported(
                    &owner.at,
                    format_args!("read of the typed property ${name} without a default value that {} declare", declarings.join(" and ")),
                );
            }
        };
        if let Some(declaring) = declaring {
            if quiet {
                value = format!("Initialized({value})");
            } else {
                if self.pure && !self.is_initialized_in_condition(owner, name, frame)? {
                    return unsupported(&owner.at, "read of a typed property without a default value in a condition");
                }
                if !self.pure {
                    id = self.check_initialized(id, &declaring, name, frame, &owner.at)?;
                    value = format!("{}.heap[{id}.object].{field}", self.state());
                }
            }
        }

        Ok(match nullsafe {
            true if kind.is_opaque() => OPAQUE.into(),
            true => format!("(IF {id} = Null THEN Null ELSE {value})"),
            false => value,
        })
    }

    fn suspend(&mut self, value: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        self.writable(at)?;
        let kind = value.map_or_else(|| Ok(Kind::Null.into()), |value| self.expression_type(value, &frame.environment))?;
        self.yielded = value.map_or(std::ptr::null(), |value| value as *const Expr);
        let waits_for_mutex = is_mutex(&kind) && !kind.nullable;
        let value = match value {
            Some(mutex) if waits_for_mutex => api::mutex::wait(self, mutex, frame, at)?,
            Some(value) => self.expression(value, frame)?,
            None => NULL.into(),
        };
        let is_awaited = kind.is(&[Kind::Promise, Kind::Scope, Kind::Deferred, Kind::Generator]);
        let is_unknown = kind.is(&[Kind::Mixed, Kind::Ambiguous, Kind::Closure]);
        if kind.kind == Kind::Never {
            return Ok(value);
        }
        if kind.is_opaque() && self.types.is_awaitable(&kind)? {
            return unsupported(at, "yield of a value that the model does not know");
        }
        let may_be_null = is_awaited && kind.nullable;
        if is_unknown || is_mutex(&kind) && !waits_for_mutex || may_be_null && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object) {
            return unsupported(at, format_args!("yield of the type {}", kind.kind));
        }
        let mode = match kind.kind {
            Kind::Promise | Kind::Deferred => "promise",
            Kind::Scope => "scope",
            Kind::Generator => "generator",
            Kind::Object if waits_for_mutex => "promise",
            _ => "value",
        };
        if mode == "promise" && kind.element.as_ref().is_some_and(|element| holds_object(element)) {
            return unsupported(at, "object in an array that a promise gives");
        }
        let hydrated = match (&kind.element, &kind.class) {
            (Some(element), _) if mode != "promise" || element.kind != Kind::Object => None,
            (Some(element), Some(operation)) => Some((element.class.clone().unwrap_or_default(), operation.clone())),
            (Some(_), None) => return unsupported(at, "object as the result of a call"),
            (None, _) => None,
        };

        let given = value.clone();
        let value = match mode {
            _ if waits_for_mutex => format!("{value}.promise"),
            "promise" => self.promise(value, &kind),
            "scope" => format!("{value}.scope"),
            _ => value,
        };
        let (value, hydrated) = match hydrated {
            Some((class, operation)) => {
                let promise = self.slot(frame, "promise");
                self.store(&promise, &value, at)?;
                (self.load(&promise), Some((class, operation, promise)))
            }
            None => (value, None),
        };
        let or_value = |kind: String, other: &str| if may_be_null { format!("(IF {given} = Null THEN {other} ELSE {kind})") } else { kind };
        let into = self.slot(frame, "t");
        let next = self.next(frame, at);
        let catch = self.catch.clone();
        let fields = vec![
            ("kind", or_value(tla::string(mode), "\"value\"")),
            ("value", or_value(value, NULL)),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("catch", tla::string(&catch)),
        ];
        self.finish("yield", fields, &[&next, &catch], &next, at)?;
        if let Some((class, operation, promise)) = hydrated {
            self.hydrate_result(&class, &operation, &promise, &into, frame, at)?;
        }

        Ok(self.load(&into))
    }

    fn hydrate_result(&mut self, class: &str, operation: &str, promise: &Place, into: &Place, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let end = self.next(frame, at);
        let values = match self.types.results(operation) {
            [] => crate::model::object_alternatives(self.types, class, self.types.breadth())?,
            values => values.to_vec(),
        };
        let given = format!("promises[Origin({}, {})].value", self.state(), self.load(promise));
        self.store(into, &format!("{}.{given}", self.state()), at)?;
        let first = self.next(frame, at);
        self.branch(&format!("HasObject({})", self.load(into)), &end, &first, &first, at)?;
        for value in values.iter().filter(|value| !value.is_null()) {
            let (then, otherwise) = (self.next(frame, at), self.next(frame, at));
            let test = format!("{} = {}", self.load(into), tla::literal(value));
            self.branch(&test, &then, &otherwise, &then, at)?;
            self.source = "\"results\"";
            self.hydrate(class, value, &format!("result of {operation}"), into, at, frame)?;
            let state = self.state();
            self.step(&format!("[{state} EXCEPT !.promises[Origin({state}, {})].value = {}]", self.load(promise), self.load(into)), at)?;
            self.jump(&end, &otherwise, at)?;
        }

        self.jump(&end, &end, at)
    }

    fn delegate(&mut self, value: &Expr, leaves: bool, frame: &Rc<Frame>) -> Result<String> {
        if self.types.of(value, &frame.environment)?.kind == Kind::Array {
            let list = Argument { name: None, value: value.clone() };
            return self.inline_method(PRELUDE, &self.project.method_at(&value.at, PRELUDE, "each")?, WORKFLOW_OBJECT.into(), &[list], frame, &value.at);
        }
        if let Node::Method { owner, name, arguments } = &value.node {
            let kind = self.types.of(owner, &frame.environment)?;
            if let (Kind::Object, Some(class)) = (kind.kind, &kind.class) {
                let method = self.project.method_at(&value.at, class, name)?;
                if !method.is_generator() {
                    return unsupported(&value.at, "yield from a method that is not a generator");
                }
                let owner = self.receiver(owner, name, kind.nullable, frame, &value.at)?;
                let environment = self.types.call(class, &method, arguments, &frame.environment)?;
                return self.inline_function(environment, owner, arguments, leaves, frame, &value.at);
            }
        }
        if let Node::Invoke { callee, arguments } = &value.node {
            return self.delegate_to_closure(callee, arguments, frame, &value.at);
        }

        unsupported(&value.at, "yield from")
    }

    fn delegate_to_closure(&mut self, callee: &Expr, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.types.of(callee, &frame.environment)?;
        if kind.closures.is_empty() || kind.nullable {
            return Err(Error::at(at, "The called closure is not known"));
        }
        if !kind.closures.iter().all(|closure| closure.function.is_generator()) {
            return unsupported(at, "yield from a closure that is not a generator");
        }
        let closure = self.expression(callee, frame)?;
        let is_split = kind.closures.len() > 1 || self.splits(arguments, frame);
        let closure = self.hold(closure, is_split, frame, at)?;

        self.dispatch(&kind.closures, &closure, arguments, frame, at)
    }

    fn logical(&mut self, left: &Expr, right: &Expr, is_and: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match self.types.absent_test(left, &frame.environment)? {
            Some(truth) if truth != is_and => return Ok(tla::boolean(truth).into()),
            Some(_) => return self.truth(right, frame),
            None => {}
        }
        if !self.changes(right, frame) && (self.pure || !self.has_unknown([right], frame)?) {
            let (left, right) = (self.truth(left, frame)?, self.truth(right, frame)?);
            return Ok(format!("({left} {} {right})", if is_and { "/\\" } else { "\\/" }));
        }
        let condition = self.truth(left, frame)?;
        let throws = self.types.of(right, &frame.environment)?.kind == Kind::Never;
        let mut evaluated = |compiler: &mut Self| if throws { compiler.expression(right, frame) } else { compiler.truth(right, frame) };
        let mut skipped = |_: &mut Self| Ok(tla::boolean(!is_and).into());

        if is_and { self.choose(&condition, &mut evaluated, &mut skipped, frame, at) } else { self.choose(&condition, &mut skipped, &mut evaluated, frame, at) }
    }

    fn choose(&mut self, condition: &str, then: Continuation<'_, 'a>, otherwise: Continuation<'_, 'a>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let (result, end) = self.open_choice(condition, then, frame, at)?;
        let value = otherwise(self)?;

        self.close_choice(&result, &end, &value, at)
    }

    fn open_choice(&mut self, condition: &str, then: Continuation<'_, 'a>, frame: &Rc<Frame>, at: &At) -> Result<(Place, String)> {
        self.writable(at)?;
        let result = self.slot(frame, "t");
        let (first, second, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.branch(condition, &first, &second, &first, at)?;
        let value = then(self)?;
        self.store(&result, &value, at)?;
        self.jump(&end, &second, at)?;

        Ok((result, end))
    }

    fn close_choice(&mut self, result: &Place, end: &str, value: &str, at: &At) -> Result<String> {
        self.store(result, value, at)?;
        self.jump(end, end, at)?;

        Ok(self.load(result))
    }

    fn coalesce(&mut self, left: &Expr, right: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let tested = self.types.of(left, &frame.environment)?;
        if tested.is_opaque() && !tested.tells_null() {
            let unknown = self.opaque(&[left], frame)?;
            if !self.changes(right, frame) {
                return Ok(self.coalesced(left, right, frame).unwrap_or(unknown));
            }
            let normal = self.normal_value(left, frame).and_then(|value| comparison(Operator::NotIdentical, &value, NULL));
            let text = format!("{} !== null", self.operand_text(left));
            let test = self.guess(&Question { text, parts: vec![left], normal, lasts: true }, frame, at)?;
            return self.choose(
                &test,
                &mut |compiler| Ok(compiler.normal_value(left, frame).unwrap_or(OPAQUE.into())),
                &mut |compiler| compiler.expression(right, frame),
                frame,
                at,
            );
        }
        let value = self.quiet(left, frame)?;

        self.otherwise(value, right, frame, at)
    }

    fn otherwise(&mut self, value: String, right: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if !self.changes(right, frame) {
            return Ok(format!("(IF {value} /= Null THEN {value} ELSE {})", self.expression(right, frame)?));
        }

        let place = self.slot(frame, "value");
        self.store(&place, &value, at)?;
        let test = format!("{} /= Null", self.load(&place));

        self.choose(&test, &mut |compiler| Ok(compiler.load(&place)), &mut |compiler| compiler.expression(right, frame), frame, at)
    }

    fn binary(&mut self, operator: Operator, left: &Expr, right: &Expr, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let values = if matches!(left.node, Node::Variable(_)) {
            let right_value = self.expression(right, frame)?;
            vec![self.expression(left, frame)?, right_value]
        } else {
            self.operands(&[left, right], frame)?
        };
        let values = self.guarded(operator, left, right, values, frame, at)?;
        if kind.is_opaque() {
            if operator == Operator::Concat {
                self.takes_unknown_text(left, frame)?;
                self.takes_unknown_text(right, frame)?;
            }
            if is_arithmetic(operator) {
                self.assume_numbers(symbol(operator), &[left, right], frame, at)?;
            }
            self.assume_unknown_operation(operator, left, right, frame, at)?;
            let is_known = !values.iter().any(|value| value == OPAQUE);
            let normal = match (is_constant(left), is_constant(right)) {
                (_, true) if is_known => comparison(operator, &values[0], &values[1]),
                (true, _) if is_known => comparison(mirrored(operator), &values[1], &values[0]),
                _ => None,
            };
            return Ok(normal.unwrap_or(OPAQUE.into()));
        }

        self.operate(operator, left, right, values, frame, at)
    }

    fn assume_unknown_operation(&mut self, operator: Operator, left: &Expr, right: &Expr, frame: &Frame, at: &At) -> Result<()> {
        if self.types.knows(operator, left, right, &frame.environment)? {
            return Ok(());
        }
        let is_text = |operand: &Expr| Ok::<_, Error>(self.types.of(operand, &frame.environment)?.kind == Kind::String);
        let is_comparison = matches!(operator, Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual)
            || matches!(operator, Operator::Greater | Operator::GreaterOrEqual | Operator::Spaceship);
        if !is_comparison && (is_text(left)? || is_text(right)?) {
            self.assume_safe("the text", "the text is a number", &format!("the operator {}", symbol(operator)), at);
        }
        self.assume_unknown(&format!("the result of the operator {}", symbol(operator)), at);

        Ok(())
    }

    fn guarded(&mut self, operator: Operator, left: &Expr, right: &Expr, values: Vec<String>, frame: &Rc<Frame>, at: &At) -> Result<Vec<String>> {
        let (failure, class, message) = match operator {
            Operator::Divide => ("= 0", "DivisionByZeroError", "Division by zero"),
            Operator::Modulo => ("= 0", "DivisionByZeroError", "Modulo by zero"),
            Operator::ShiftLeft | Operator::ShiftRight => ("< 0", "ArithmeticError", "Bit shift by negative number"),
            _ => return Ok(values),
        };
        for operand in [left, right] {
            let kind = self.expression_type(operand, &frame.environment)?;
            if !kind.is(&[Kind::Int, Kind::Mixed, Kind::Opaque, Kind::String, Kind::Bool, Kind::Null]) {
                return unsupported(&operand.at, format_args!("operator {} for the type {}", symbol(operator), kind.kind));
            }
        }
        if operator == Operator::Divide {
            self.assume_unknown("the quotient", at);
        }
        let constant = self.project.evaluate(right, frame.environment.constant_scope(right)).ok().and_then(|value| value.as_i64());
        if constant.is_some_and(|number| number > 0 || number < 0 && failure == "= 0") {
            return Ok(values);
        }
        let divisor = self.expression_type(right, &frame.environment)?;
        if divisor.is_opaque() || divisor.kind == Kind::String || self.types.in_condition.get() && frame.environment.parent.is_some() {
            let correct = if failure == "= 0" { "the value is not zero" } else { "the value is not negative" };
            let operator = format!("the operator {}", symbol(operator));
            self.assume_safe(&format!("the right side of {operator}"), correct, &operator, at);
            return Ok(values);
        }
        if self.pure {
            return unsupported(at, format_args!("operator {} in a condition with a right side that is not constant", symbol(operator)));
        }
        let places = [self.slot(frame, "left"), self.slot(frame, "right")];
        for (place, value) in places.iter().zip(&values) {
            self.store(place, value, at)?;
        }
        let (failed, passed) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("Number({}) {failure}", self.load(&places[1])), &failed, &passed, &failed, at)?;
        self.raise(class, tla::string(message), frame, at)?;
        self.jump(&passed, &passed, at)?;

        Ok(places.iter().map(|place| self.load(place)).collect())
    }

    fn operate(&mut self, operator: Operator, left: &Expr, right: &Expr, mut values: Vec<String>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut kinds = [self.expression_type(left, &frame.environment)?, self.expression_type(right, &frame.environment)?];
        if kinds.iter().all(is_time) {
            if !matches!(operator, Operator::Identical | Operator::NotIdentical) {
                for value in &mut values {
                    value.push_str(".time");
                }
            }
            kinds = [Kind::Int.into(), Kind::Int.into()];
        }
        match operator {
            Operator::Concat => {
                let [first, second] = &kinds;
                return Ok(concatenate(&[text(values[0].clone(), first, &left.at)?, text(values[1].clone(), second, &right.at)?]));
            }
            Operator::Equal | Operator::NotEqual | Operator::Identical | Operator::NotIdentical => {
                let test = equal(&values[0], &kinds[0], &values[1], &kinds[1], at)?;
                let is_negated = matches!(operator, Operator::NotEqual | Operator::NotIdentical);
                return Ok(if is_negated { format!("~{test}") } else { test });
            }
            Operator::Divide | Operator::Coalesce | Operator::And | Operator::Or | Operator::Xor | Operator::InstanceOf => return unsupported(at, "operator"),
            _ => {}
        }
        let symbol = symbol(operator);
        for operand in &kinds {
            if !operand.is(&[Kind::Int, Kind::Mixed]) {
                return unsupported(at, format_args!("operator {symbol} for the type {}", operand.kind));
            }
        }

        let [first, second] = [&values[0], &values[1]];
        let checked = match operator {
            Operator::Add => "Plus",
            Operator::Subtract => "Minus",
            Operator::Multiply => "Times",
            Operator::Power => "Power",
            Operator::ShiftLeft => "ShiftLeft",
            Operator::Modulo => return Ok(format!("Remainder(Number({first}), Number({second}))")),
            Operator::BitAnd => return Ok(format!("BitAnd(Number({first}), Number({second}))")),
            Operator::BitOr => return Ok(format!("BitOr(Number({first}), Number({second}))")),
            Operator::BitXor => return Ok(format!("BitXor(Number({first}), Number({second}))")),
            Operator::ShiftRight => return Ok(format!("ShiftRight(Number({first}), Number({second}))")),
            Operator::Spaceship => return Ok(format!("Comparison(Rank({first}, {second}), Rank({second}, {first}))")),
            _ => return Ok(format!("(Rank({first}, {second}) {symbol} Rank({second}, {first}))")),
        };

        Ok(format!("{checked}(Number({first}), Number({second}), {})", range_message(at)))
    }

    fn isset(&mut self, expressions: &[Expr], frame: &Rc<Frame>) -> Result<String> {
        if let [first, _, ..] = expressions
            && self.has_unknown(expressions, frame)?
        {
            let part = |items: &[Expr]| Expr { at: first.at.clone(), node: Node::Isset(items.to_vec()) };
            return self.logical(&part(&expressions[..1]), &part(&expressions[1..]), true, frame, &first.at);
        }
        let mut conditions = vec![];
        for expression in expressions {
            if expressions.len() > 1 && self.changes(expression, frame) {
                return unsupported(&expression.at, "change in isset()");
            }
            if self.types.of(expression, &frame.environment)?.is_opaque() {
                self.quiet(expression, frame)?;
                let normal = self.normal_value(expression, frame).and_then(|value| comparison(Operator::NotIdentical, &value, NULL));
                let text = format!("isset({})", self.source_text(expression));
                return self.guess(&Question { text, parts: vec![expression], normal, lasts: true }, frame, &expression.at);
            }
            conditions.push(format!("({} /= Null)", self.quiet(expression, frame)?));
        }

        Ok(format!("({})", conditions.join(" /\\ ")))
    }

    fn instance_of(&mut self, expression: &Expr, class: &str, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
        if kind.kind == Kind::Opaque {
            self.expression(expression, frame)?;
            let text = format!("{} instanceof {class}", self.operand_text(expression));
            return self.guess(&Question { text, parts: vec![expression], normal: None, lasts: true }, frame, &expression.at);
        }
        if kind.kind != Kind::Throwable {
            let mut answers = vec![];
            match kind.kind {
                Kind::Int | Kind::String | Kind::Bool | Kind::Array | Kind::Null => answers.push(Some(false)),
                Kind::Enum => answers.push((kind.class.as_deref() == Some(class)).then_some(true)),
                Kind::Object => {
                    for candidate in kind.class.iter().chain(&kind.classes) {
                        let is_final = self.project.find(candidate)?.is_some_and(|found| found.is_final);
                        answers.push(if self.project.is_a(candidate, class)? { Some(true) } else { is_final.then_some(false) });
                    }
                }
                _ => answers.push(None),
            }
            let Some(Some(answer)) = answers.first().copied().filter(|first| answers.iter().all(|other| other == first)) else {
                return unsupported(&expression.at, format_args!("instanceof of the type {}", kind.kind));
            };
            let value = self.expression(expression, frame)?;
            return Ok(if answer && kind.nullable { format!("({value} /= Null)") } else { tla::boolean(answer).into() });
        }
        let value = self.expression(expression, frame)?;
        let test = format!("{value}.class \\in {}", self.subclasses(class));
        let test = if kind.nullable { format!("({value} /= Null /\\ {test})") } else { format!("({test})") };
        self.ask_class(class);
        let text = format!("{} instanceof {}", self.source_text(expression), short_name(class));
        failures::notice(self, &Asked { expression, failure: &value, text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }

    fn is_exactly(&mut self, expression: &Expr, class: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut value = self.expression(expression, frame)?;
        if self.types.of(expression, &frame.environment)?.nullable {
            let place = self.slot(frame, "failure");
            self.store(&place, &value, at)?;
            let (failed, read) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{} = Null", self.load(&place)), &failed, &read, &failed, at)?;
            self.type_error("Cannot use \"::class\" on null", frame, at)?;
            self.jump(&read, &read, at)?;
            value = self.load(&place);
        }
        if !self.project.is_a(class, "Throwable")? {
            return Ok(tla::boolean(false).into());
        }

        let test = format!("({value}.class = {})", self.throwable(class)?);
        self.questions.exact_classes.insert(class.into());
        let text = format!("{}::class === {}::class", self.source_text(expression), short_name(class));
        failures::notice(self, &Asked { expression, failure: &value, text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }

    fn instance_of_named(&mut self, expression: &Expr, class: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let (kind, name) = (self.types.of(expression, &frame.environment)?, self.types.of(class, &frame.environment)?);
        if kind.kind != Kind::Throwable || name.kind != Kind::String || name.nullable {
            return unsupported(&class.at, "instanceof with a class name that is not constant");
        }
        self.names_classes = true;
        let values = self.operands(&[expression, class], frame)?;
        let test = format!("({} /= Null /\\ {}.class \\in {SUBCLASSES_NAMED}({}))", values[0], values[0], values[1]);
        self.questions.exact_classes.extend(failures::CLASSES.map(Into::into));
        let text = format!("{} instanceof {}", self.source_text(expression), self.source_text(class));
        failures::notice(self, &Asked { expression, failure: &values[0], text, answer: &test, read: Read::Kind }, frame)?;

        Ok(test)
    }

    fn ternary(&mut self, condition: &Expr, then: &Expr, otherwise: &Expr, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match self.types.absent_test(condition, &frame.environment)? {
            Some(true) => return self.expression(then, frame),
            Some(false) => return self.expression(otherwise, frame),
            None => {}
        }
        let condition = self.truth(condition, frame)?;
        if !self.changes(then, frame) && !self.changes(otherwise, frame) {
            let (then, otherwise) = (self.expression(then, frame)?, self.expression(otherwise, frame)?);
            return Ok(format!("(IF {condition} THEN {then} ELSE {otherwise})"));
        }

        self.choose(&condition, &mut |compiler| compiler.expression(then, frame), &mut |compiler| compiler.expression(otherwise, frame), frame, at)
    }

    fn choice(&mut self, subject: &Expr, arms: &[Arm], default: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.expression_type(subject, &frame.environment)?;
        if matches!(subject.node, Node::Bool(true)) {
            return self.arms((subject, &kind, &|_| tla::boolean(true).into()), arms, default, frame, at);
        }
        if self.pure {
            let value = self.expression(subject, frame)?;
            return self.arms((subject, &kind, &|_| value.clone()), arms, default, frame, at);
        }
        let place = self.subject(subject, frame, at)?;

        self.arms((subject, &kind, &|state| place.read(state)), arms, default, frame, at)
    }

    fn arms(&mut self, (subject, kind, value): Subject, arms: &[Arm], default: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let is_true = matches!(subject.node, Node::Bool(true));
        let mut levels = vec![];
        for arm in arms {
            let mut remaining = arm.conditions.as_slice();
            let asks = !self.pure && (kind.is_opaque() || self.has_unknown(remaining, frame)?);
            while !remaining.is_empty() {
                let length = if asks { 1 } else { usize::MAX };
                let length =
                    length.min(remaining.iter().skip(1).position(|condition| self.changes(condition, frame)).map_or(remaining.len(), |index| index + 1));
                let (part, later) = remaining.split_at(length);
                remaining = later;
                let mut conditions = vec![];
                for condition in part {
                    if is_true && self.types.absent_test(condition, &frame.environment)? == Some(false) {
                        continue;
                    }
                    let other_kind = self.types.of(condition, &frame.environment)?;
                    if is_true && other_kind.is_bool() {
                        conditions.push(self.truth(condition, frame)?);
                        continue;
                    }
                    let other = self.expression(condition, frame)?;
                    conditions.push(if kind.is_opaque() || other_kind.is_opaque() {
                        let text = format!("{} === {}", self.operand_text(subject), self.operand_text(condition));
                        let known = value(&self.state());
                        let normal = if is_constant(condition) { comparison(Operator::Identical, &known, &other) } else { None };
                        self.guess(&Question { text, parts: vec![subject, condition], normal, lasts: true }, frame, &condition.at)?
                    } else {
                        equal(&value(&self.state()), kind, &other, &other_kind, &condition.at)?
                    });
                }
                if conditions.is_empty() {
                    continue;
                }
                let test = format!("({})", conditions.join(" \\/ "));
                levels.push(match self.pure {
                    true => Level::Pure(test, self.expression(&arm.body, frame)?),
                    false => {
                        let (result, end) = self.open_choice(&test, &mut |compiler| compiler.expression(&arm.body, frame), frame, at)?;
                        Level::Choice(result, end)
                    }
                });
            }
        }
        let mut value = match default {
            Some(default) => self.expression(default, frame)?,
            None => {
                let message = match kind.kind == Kind::Enum || kind.is_opaque() {
                    true => OPAQUE.to_string(),
                    false => format!("Unhandled({})", value(&self.state())),
                };
                self.raise("UnhandledMatchError", message, frame, at)?
            }
        };
        for level in levels.into_iter().rev() {
            value = match level {
                Level::Pure(test, then) => format!("(IF {test} THEN {then} ELSE {value})"),
                Level::Choice(result, end) => self.close_choice(&result, &end, &value, at)?,
            };
        }

        Ok(value)
    }

    pub(crate) fn raise(&mut self, class: &str, message: String, frame: &Frame, at: &At) -> Result<String> {
        self.locate(PHP_ERROR, short_name(class), at);
        let error = format!("Throwable({}, {message}, Null)", self.throwable(class)?);
        self.throw(error, frame, at)?;

        Ok(NULL.into())
    }

    pub(crate) fn throwable(&mut self, class: &str) -> Result<String> {
        let name = short_name(class);
        let known = self.throwables.entry(name.into()).or_insert_with(|| class.into());
        if known != class {
            return Err(Error::Project(format!("The classes {class} and {known} have the same short name.")));
        }

        Ok(tla::string(name))
    }

    pub(crate) fn promise(&self, value: String, kind: &Type) -> String {
        match kind.kind {
            Kind::Scope => format!("{}.scopes[{value}.scope].promise", self.state()),
            Kind::Ambiguous => format!("(IF \"scope\" \\in DOMAIN {value} THEN {}.scopes[{value}.scope].promise ELSE {value}.promise)", self.state()),
            Kind::Deferred => format!("{value}.deferred"),
            _ => format!("{value}.promise"),
        }
    }

    pub fn show(types: &Types, objects: &crate::types::Objects, value: &str, state: &str, path: &[&str], public: bool, marshalled: bool) -> Option<String> {
        use crate::types::Objects;
        let shown = match objects {
            Objects::None => return Some(format!("Plain({value})")),
            Objects::Unknown => return None,
            Objects::One(class) => {
                if path.contains(&class.as_str()) {
                    return None;
                }
                let path = [path, &[class.as_str()]].concat();
                let mut entries = vec![];
                let mut omits = false;
                for property in types.project.properties(class).ok()?.into_iter().filter(|field| !public || field.is_public) {
                    let name = &property.name;
                    let field = format!("{state}.heap[{value}.object].{}", tla::identifier(name));
                    let kind = types.property(class, name).ok()?;
                    if kind.holds_handle() {
                        return None;
                    }
                    let documented = match (&kind.objects, &property.doc) {
                        (Objects::None, Some(doc)) if kind.kind == Kind::Array => types.documented_list(doc).ok()?.objects,
                        _ => Objects::None,
                    };
                    let is_class = property.hint.as_ref().is_some_and(is_class_hint);
                    let value = format!("Initialized({field})");
                    let mut item = match documented {
                        Objects::None | Objects::Unknown => Self::show(types, &kind.objects, &value, state, &path, public, marshalled && is_class)?,
                        elements => Self::show(types, &elements, &value, state, &path, public, false)?,
                    };
                    if public && !marshalled && property.hint.is_some() && property.default.is_none() {
                        omits = true;
                        item = format!("IF {field} = Uninitialized THEN Uninitialized ELSE {item}");
                    }
                    entries.push(tla::entry(&tla::string(name), &item));
                }
                let field = format!("field{}", path.len());
                let shown = match omits {
                    true => format!("SelectSeq({}, LAMBDA {field} : {field}.value /= Uninitialized)", tla::sequence(entries)),
                    false => tla::sequence(entries),
                };
                match marshalled {
                    true => shown,
                    false => format!("IF HasObject({value}) THEN {shown} ELSE Plain({value})"),
                }
            }
            Objects::Each(_) | Objects::Keys(_) => {
                let index = format!("index{}", path.len());
                let path = [path, &[""]].concat();
                let key = format!("{value}[{index}].key");
                let item = format!("{value}[{index}].value");
                let show = |child| Self::show(types, child, &item, state, &path, public, false);
                let result = if let Objects::Each(child) = objects {
                    show(child)?
                } else if let Objects::Keys(fields) = objects {
                    let mut result = item.clone();
                    for (name, child) in fields.iter() {
                        result = format!("IF ToString({key}) = ToString({}) THEN {} ELSE {result}", tla::key(name), show(child)?);
                    }
                    format!("({result})")
                } else {
                    return None;
                };
                format!("[{index} \\in 1..Len({value}) |-> {}]", tla::entry(&key, &result))
            }
        };
        Some(format!("(IF {value} = Null THEN Null ELSE {shown})"))
    }

    fn export(&mut self, value: String, kind: &Type, at: &At) -> Result<String> {
        if kind.kind == Kind::Opaque && kind.class.as_deref() == Some(ENCODED_VALUES) {
            return Ok(tla::sequence([]));
        }
        if kind.is_opaque() && kind.class.as_deref() != Some("string") && kind.objects == crate::types::Objects::None {
            return Ok(OPAQUE.into());
        }
        if kind.is(&[Kind::Throwable, Kind::Closure, Kind::Generator, Kind::Deferred, Kind::Ambiguous]) {
            return unsupported(at, format_args!("payload of the type {}", kind.kind));
        }
        match Self::show(self.types, &kind.objects, &value, &self.state(), &[], true, true) {
            Some(value) => Ok(value),
            None => {
                self.types.hidden_object.set(true);
                Ok(OPAQUE.into())
            }
        }
    }

    fn fresh(&mut self, name: &str) -> String {
        self.bound += 1;

        format!("{name}{}", self.bound)
    }

    fn encoded(&mut self, value: String, kind: &Type, at: &At) -> Result<String> {
        if kind.kind == Kind::Ambiguous || kind.holds_handle() {
            self.assume_unknown("the payload of a promise, a scope or a stub", at);
            return Ok(OPAQUE.into());
        }

        self.export(value, kind, at)
    }

    fn payload(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        let mut result = vec![];
        for (value, expression) in self.operands(expressions, frame)?.into_iter().zip(expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            result.push(self.encoded(value, &kind, &expression.at)?);
        }

        Ok(tla::sequence(result))
    }

    fn argument_payload(&mut self, class: &str, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
        let expressions: Vec<_> = arguments.iter().map(|argument| &argument.value).collect();
        let method = self.project.method_at(at, class, name)?;
        let owner = self.project.scope(class, &method)?;
        if arguments.iter().all(|argument| argument.name.is_none()) {
            let payload = self.payload(&expressions, frame)?;
            if let Some(receiver) = self.receiver_kind(class)?
                && let Some(message) = misuse::too_few_arguments(receiver, &owner, &method.name, &method.parameters, arguments)
            {
                self.report_misuse(misuse::ARGUMENT_COUNT, &message, at)?;
            }
            return Ok(Some(payload));
        }
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Overwrites(_) | Misbinding::Unknown(..)) if arguments.len() > method.parameters.len() => {
                self.values(arguments, frame)?;
                let message = misuse::too_many_arguments(&owner, &method.name, method.parameters.len(), arguments.len());
                return self.misuse(misuse::INVALID_ARGUMENT, &message, frame, at).map(|_| None);
            }
            Err(Misbinding::Overwrites(name)) => {
                self.values(arguments, frame)?;
                let message = misuse::conflicting_argument(&owner, &method.name, &method.parameters, &name);
                return self.misuse(misuse::INVALID_ARGUMENT, &message, frame, at).map(|_| None);
            }
            Err(Misbinding::Unknown(name, at)) => return unsupported(&at, format_args!("named argument ${name} that the method does not declare")),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let mut values = vec![];
        for (value, expression) in self.operands(&expressions, frame)?.into_iter().zip(&expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            values.push(self.encoded(value, &kind, &expression.at)?);
        }
        let mut ordered = vec![];
        for (parameter, given) in method.parameters.iter().zip(bound) {
            let value = match (given, &parameter.default) {
                (Some(index), _) => values[index].clone(),
                (None, Some(default)) => {
                    let value = self.project.evaluate(default, &owner)?;
                    if tla::outside_the_model(&value).is_some() {
                        return Err(outside_the_range(&default.at));
                    }
                    self.export(tla::literal(&value), &of_value(&value), &default.at)?
                }
                (None, None) => return self.misuse(misuse::INVALID_ARGUMENT, &misuse::missing_argument(&parameter.name), frame, at).map(|_| None),
            };
            ordered.push(value);
        }

        Ok(Some(tla::sequence(ordered)))
    }

    fn array_payload(&mut self, expression: Option<&Expr>, frame: &Rc<Frame>) -> Result<String> {
        match expression.map(|expression| (&expression.node, &expression.at)) {
            None => Ok(tla::sequence([])),
            Some((Node::Array(items), _)) => self.payload(&items.iter().flatten().map(|item| &item.value).collect::<Vec<_>>(), frame),
            Some((_, at)) => Err(Error::at(at, "The arguments must be an array literal")),
        }
    }

    fn create(&mut self, class: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let created = kind.class.as_deref().unwrap_or(class);
        if self.project.is_own(created) && self.project.method(created, "__destruct")?.is_some() {
            return unsupported(at, format_args!("new object of the class {created} with a destructor"));
        }
        let class = match (kind.kind, &kind.class) {
            (Kind::Deferred, _) => return self.call("deferred", vec![], frame, at),
            (Kind::Throwable, _) => return self.create_throwable(class, arguments, frame, at),
            (Kind::Object, Some(class)) => class,
            (Kind::Opaque, _) if is_php_data(class) && !TIME_CLASSES.contains(&class) || self.project.has_no_source(class)? => {
                return self.foreign_call(&format!("new {}", short_name(class)), class, arguments, frame, at);
            }
            (Kind::Opaque, _) => {
                if !arguments.is_empty() {
                    self.assume_safe(&format!("the value of new {class}()"), "the constructor raises no PHP error", &format!("new {class}()"), at);
                }
                return self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
            }
            _ => return unsupported(at, "new object"),
        };
        self.writable(at)?;
        let constructor = self.project.method(class, CONSTRUCTOR)?;
        let values = match &constructor {
            Some(constructor) => match self.arguments(&self.project.scope(class, constructor)?, constructor, arguments, frame, at)? {
                Some(values) => values,
                None => return Ok(NULL.into()),
            },
            None => vec![],
        };
        let mut places = vec![];
        for (name, value) in values {
            let place = self.slot(frame, "argument");
            self.store(&place, &value, at)?;
            places.push((name, place));
        }

        let id = self.slot(frame, "object");
        let fields = tla::fields(&self.fields(class)?);
        self.call_into("new", vec![("fields", fields)], &id, frame, at)?;
        if let Some(constructor) = constructor {
            let environment = self.types.call(class, &constructor, arguments, &frame.environment)?;
            let values: Vec<_> = places.iter().map(|(name, place)| (name.clone(), self.load(place))).collect();
            self.inline(environment, &values, Some(&id), frame, at, Link::Call)?;
        }

        Ok(self.load(&id))
    }

    fn create_throwable(&mut self, class: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if class == NEXUS_FAILURE {
            return unsupported(at, "new NexusOperationFailure()");
        }
        let names: Vec<_> = match self.project.method(class, CONSTRUCTOR)? {
            Some(constructor) => constructor.parameters.iter().map(|parameter| parameter.name.clone()).collect(),
            None => ["message", "code", "previous"].map(Into::into).to_vec(),
        };
        let position = |name: &str| names.iter().position(|other| other == name);
        let given = |name: &str| position(name).and_then(|position| argument(arguments, position, name));
        let given: Vec<_> = ["message", "type", "nonRetryable", "previous"].into_iter().filter_map(|name| Some((name, given(name)?))).collect();
        let operands = self.values(arguments, frame)?;
        let mut values = HashMap::new();
        for (name, expression) in given {
            let index = arguments.iter().position(|argument| std::ptr::eq(&argument.value, expression)).unwrap_or_default();
            let kind = self.types.of(expression, &frame.environment)?;
            let is_text = kind.kind == Kind::String && !kind.nullable;
            if name == "message" && !is_text && !kind.is(&[Kind::Never]) && !kind.is_opaque() {
                return unsupported(&expression.at, "argument that can fail the type of the parameter $message");
            }
            values.insert(name, if kind.is_opaque() { OPAQUE.into() } else { operands[index].clone() });
        }
        let is_application = self.project.is_a(class, APPLICATION_FAILURE)?;
        let has_application_message = is_application && !exceptions::has_own_constructor(self.project, class)?;
        let is_own = !has_application_message && !class.starts_with("Temporal\\") && self.project.method(class, CONSTRUCTOR)?.is_some();
        if is_own {
            let named = names.iter().enumerate().filter_map(|(position, name)| {
                let index = arguments.iter().position(|argument| argument.name.as_ref() == Some(name));
                let index = index.or_else(|| arguments.get(position).filter(|argument| argument.name.is_none()).map(|_| position))?;
                let is_known = self.types.of(&arguments[index].value, &frame.environment).is_ok_and(|kind| !kind.is_opaque());
                Some((name.clone(), if is_known { operands[index].clone() } else { OPAQUE.into() }))
            });
            values = self.given_to_the_exception(class, named.collect(), at)?;
        }
        let message = match values.get("message") {
            None if is_own => OPAQUE.into(),
            None => tla::string(""),
            Some(message) if has_application_message => {
                let (Some(kind), Some(retryable)) = (values.get("type"), values.get("nonRetryable")) else {
                    return unsupported(at, "ApplicationFailure without the argument type or nonRetryable");
                };
                let parts = [kind, message, retryable];
                if parts.contains(&&OPAQUE.to_string()) { OPAQUE.into() } else { format!("ApplicationMessage({}, {}, {})", parts[0], parts[1], parts[2]) }
            }
            Some(message) => message.clone(),
        };
        if message == OPAQUE {
            self.types.learn_message(class);
        }

        let details = if has_application_message { getters::created(&values) } else { None };
        let failure = format!("Throwable({}, {message}, {})", self.throwable(class)?, values.remove("previous").unwrap_or_else(|| NULL.into()));

        let is_sent_as_parent = is_application && class != APPLICATION_FAILURE;
        let failure = if is_sent_as_parent { format!("([sent |-> \"ApplicationFailure\"] @@ {failure})") } else { failure };

        Ok(details.map_or_else(|| failure.clone(), |details| format!("Described({failure}, {details})")))
    }

    fn given_to_the_exception(&self, class: &str, values: HashMap<String, String>, at: &At) -> Result<HashMap<&'static str, String>> {
        let Some(constructor) = self.project.method(class, CONSTRUCTOR)? else {
            return Ok(["message", "previous"].into_iter().filter_map(|name| Some((name, values.get(name)?.clone()))).collect());
        };
        let scope = self.project.scope(class, &constructor)?;
        let given = constructor.body.iter().find_map(|statement| match &statement.kind {
            StatementKind::Expression(Expr { node: Node::StaticMethod { class, name, arguments }, .. })
                if class == "parent" && name.eq_ignore_ascii_case(CONSTRUCTOR) =>
            {
                Some(arguments)
            }
            _ => None,
        });
        let Some(given) = given else { return Ok(HashMap::from([("message", OPAQUE.into())])) };
        let value = |expression: &Expr| match (self.project.evaluate(expression, &scope), &expression.node) {
            (Ok(Value::String(text)), _) => tla::string(&text),
            (Ok(Value::Null), _) => NULL.into(),
            (_, Node::Variable(name)) if !constructor.body.iter().any(|statement| statement.expressions().iter().any(|part| writes(part, name))) => {
                let parameter = constructor.parameters.iter().find(|parameter| &parameter.name == name);
                let default = parameter.and_then(|parameter| parameter.default.as_ref()).map(|default| self.project.evaluate(default, &scope));
                values.get(name).cloned().unwrap_or_else(|| match default {
                    Some(Ok(Value::String(text))) => tla::string(&text),
                    Some(Ok(Value::Null)) => NULL.into(),
                    _ => OPAQUE.into(),
                })
            }
            _ => OPAQUE.into(),
        };
        let mut parent = String::new();
        for name in &self.project.class(&scope)?.parents {
            if parent.is_empty() && self.project.find(name)?.is_none_or(|class| class.kind == ClassKind::Class) {
                parent.clone_from(name);
            }
        }
        let names: Vec<String> = match self.project.method(&parent, CONSTRUCTOR)? {
            Some(constructor) => constructor.parameters.iter().map(|parameter| parameter.name.clone()).collect(),
            None => ["message", "code", "previous"].map(Into::into).to_vec(),
        };
        let given = names.into_iter().enumerate().filter_map(|(position, name)| Some((name.clone(), value(argument(given, position, &name)?)))).collect();
        let result = self.given_to_the_exception(&parent, given, at)?;
        if result.get("previous").is_some_and(|previous| previous == OPAQUE) {
            return unsupported(at, format_args!("previous exception that the constructor of {class} changes"));
        }

        Ok(result)
    }

    fn overwrites(&mut self, name: &str, frame: &Frame, at: &At) -> Result<String> {
        self.raise("Error", tla::string(&format!("Named parameter ${name} overwrites previous argument")), frame, at)
    }

    fn arguments(&mut self, scope: &str, method: &Function, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<Vec<(String, String)>>> {
        self.callers.insert(frame.environment.class.clone());
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name) | Misbinding::Overwrites(name)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Unknown(name, _)) => return self.raise("Error", tla::string(&format!("Unknown named parameter ${name}")), frame, at).map(|_| None),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let expressions: Vec<&Expr> =
            arguments.iter().map(|argument| if let Node::Unpack(list) = &argument.value.node { list } else { &argument.value }).collect();
        self.assume_array(arguments, frame)?;
        expressions.iter().for_each(|expression| self.follow_input(expression));
        let mut values = self.operands(&expressions, frame)?;
        if let Some(argument) =
            arguments.iter().find(|argument| is_unpacked(argument)).filter(|_| method.parameters.iter().any(|parameter| !parameter.variadic))
        {
            self.assume_safe("the items of the argument unpacking", "the items fit the parameters", "the argument unpacking", &argument.value.at);
        }
        let nullable = if self.pure { vec![] } else { self.nullable_arguments(scope, method, &bound, arguments, frame)? };
        self.reject_null(&nullable, &mut values, frame, at)?;
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            if parameter.by_reference {
                let given = bound[position].map(|index| (index, &arguments[index].value));
                match given.map(|(index, value)| (index, referenced(value))) {
                    Some((index, Some(name))) if !self.pure => values[index] = name.into(),
                    Some((_, Some(_))) => return unsupported(at, "effect in a condition"),
                    _ => return unsupported(given.map_or(at, |(_, value)| &value.at), REFERENCE_ARGUMENT),
                }
            }
            if parameter.variadic && self.types.has_unknown_rest(arguments, position, &frame.environment)? {
                self.types.learn_parameter(method, parameter, Type::opaque("array"))?;
                result.push((parameter.name.clone(), OPAQUE.into()));
                continue;
            }
            if parameter.variadic {
                for argument in arguments.iter().skip(position) {
                    let passed = match &argument.value.node {
                        Node::Unpack(list) => self.types.of(list, &frame.environment)?.element_or_mixed(),
                        _ => self.types.of(&argument.value, &frame.environment)?,
                    };
                    if let Some(hint) = &parameter.hint
                        && !self.fits(hint, &passed, scope)?
                        && !self.assumes_fit(&passed, hint, &format!("the argument ${} of {scope}::{}()", parameter.name, method.name), &argument.value.at)?
                    {
                        return unsupported(&argument.value.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
                    }
                    self.types.learn_parameter(method, parameter, Type::list(Some(passed)))?;
                }
                let first = arguments.iter().position(is_unpacked).unwrap_or(arguments.len());
                let listed = values[..first].iter().skip(position).enumerate();
                let listed = tla::sequence(listed.map(|(key, value)| tla::entry(&key.to_string(), value)));
                let rest = values[first..].iter().fold(listed, |rest, list| format!("Merged({rest}, {list})"));
                result.push((parameter.name.clone(), rest));
                continue;
            }
            let value = match (bound[position], &parameter.default) {
                (Some(index), _) if is_unpacked(&arguments[index]) => {
                    self.types.learn_parameter(method, parameter, self.types.given(&arguments[index].value, &frame.environment)?)?;
                    OPAQUE.into()
                }
                (Some(index), _) => {
                    let passed = self.types.of(&arguments[index].value, &frame.environment)?;
                    if let Some(hint) = &parameter.hint
                        && !nullable.contains(&index)
                        && !self.fits(hint, &passed, scope)?
                        && !self.assumes_fit(
                            &passed,
                            hint,
                            &format!("the argument ${} of {scope}::{}()", parameter.name, method.name),
                            &arguments[index].value.at,
                        )?
                    {
                        return unsupported(&arguments[index].value.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
                    }
                    self.types.learn_parameter(method, parameter, passed)?;
                    values[index].clone()
                }
                (None, Some(default)) if matches!(default.node, Node::New { .. }) => self.expression(default, frame)?,
                (None, Some(default)) => self.constant(default, scope)?,
                (None, None) => return Err(Error::at(&parameter.at, format!("The argument ${} has no value", parameter.name))),
            };
            result.push((parameter.name.clone(), value));
        }

        Ok(Some(result))
    }

    fn nullable_arguments(&self, scope: &str, method: &Function, bound: &[Option<usize>], arguments: &[Argument], frame: &Rc<Frame>) -> Result<Vec<usize>> {
        let mut result = vec![];
        for (parameter, index) in method.parameters.iter().zip(bound) {
            if let (Some(hint), Some(index)) = (&parameter.hint, *index) {
                let passed = self.types.given(&arguments[index].value, &frame.environment)?;
                if passed.nullable && self.accepts(hint, &passed, scope)? == Some(true) && !self.fits(hint, &passed, scope)? {
                    result.push(index);
                }
            }
        }

        Ok(result)
    }

    fn reject_null(&mut self, nullable: &[usize], values: &mut [String], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if nullable.is_empty() {
            return Ok(());
        }
        let mut places = vec![];
        for value in values.iter() {
            let place = self.slot(frame, "argument");
            self.store(&place, value, at)?;
            places.push(place);
        }
        let has_null = nullable.iter().map(|index| format!("{} = Null", self.load(&places[*index]))).collect::<Vec<_>>().join(" \\/ ");
        let (failed, called) = (self.next(frame, at), self.next(frame, at));
        self.branch(&has_null, &failed, &called, &failed, at)?;
        self.raise("TypeError", OPAQUE.into(), frame, at)?;
        self.types.learn_message("TypeError");
        self.jump(&called, &called, at)?;
        for (value, place) in values.iter_mut().zip(&places) {
            *value = self.load(place);
        }

        Ok(())
    }

    fn inline(
        &mut self,
        environment: Rc<Environment>,
        values: &[(String, String)],
        object: Option<&Place>,
        caller: &Rc<Frame>,
        at: &At,
        link: Link,
    ) -> Result<String> {
        let function = environment.function.clone();
        if caller.runs(&function) {
            return unsupported(at, "recursion");
        }

        let start = (self.loops > 0).then(|| self.next(caller, at));
        let mut slots = HashMap::new();
        for (name, value) in values {
            if function.parameters.iter().any(|parameter| parameter.by_reference && &parameter.name == name) {
                let Some(place) = self.place(value, caller) else { return unsupported(at, REFERENCE_ARGUMENT) };
                slots.insert(name.clone(), place);
                continue;
            }
            if !self.types.variable(name, &environment)?.is_static() {
                let place = self.slot(caller, name);
                self.store(&place, value, at)?;
                slots.insert(name.clone(), Place { is_cell: function.refers(name), ..place });
            }
        }
        if let Some(object) = object {
            slots.insert("this".into(), object.clone());
        }
        let given: Vec<String> = slots.keys().cloned().collect();
        let entry = self.block.clone();
        if let Some(start) = &start {
            self.jump(start, start, at)?;
        }
        let end = self.next(caller, at);
        let result = self.slot(caller, "t");
        let mut frame = Frame::new(environment, caller.routine, link, Some(caller.clone()));
        frame.slots = slots.into();
        frame.returns = Some((end.clone(), result.clone()));
        let frame = Rc::new(frame);
        self.share_variables(&frame, at)?;

        if function.name == CONSTRUCTOR {
            self.promote(&function, &frame)?;
        }
        let catch = self.catch.clone();
        let body = self.body(&frame, at);
        self.catch = catch;
        body?;
        if start.is_some() {
            self.block = entry;
            self.clear_variables(&frame, &given, at)?;
        }
        self.block = Some(end);

        Ok(self.load(&result))
    }

    fn clear_variables(&mut self, frame: &Frame, given: &[String], at: &At) -> Result<()> {
        let slots = frame.slots.borrow();
        let mut cleared: Vec<_> = slots.iter().filter(|(name, place)| !place.is_cell && !given.contains(name)).map(|(_, place)| place).collect();
        cleared.sort_by_key(|place| &place.slot);
        for place in cleared {
            self.store(place, NULL, at)?;
        }
        let block = self.writable(at)?;
        block.exit[1].1 = block.state.clone();

        Ok(())
    }

    fn promote(&mut self, constructor: &Function, frame: &Rc<Frame>) -> Result<()> {
        for parameter in constructor.parameters.iter().filter(|parameter| parameter.promoted) {
            let kind = self.types.variable(&parameter.name, &frame.environment)?;
            if let Some(property) = self.project.property(&frame.environment.scope, &parameter.name)? {
                self.types.learn_property(&property, kind.clone())?;
            }
            if !kind.is_static() {
                let (id, value) = (self.read("this", frame, &parameter.at)?, self.read(&parameter.name, frame, &parameter.at)?);
                self.store_property(&id, &parameter.name, &value, &parameter.at)?;
            }
        }

        Ok(())
    }

    fn inline_method(&mut self, class: &str, method: &Rc<Function>, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let environment = self.types.call(class, method, arguments, &frame.environment)?;

        self.inline_function(environment, owner, arguments, false, frame, at)
    }

    fn receiver(&mut self, owner: &Expr, name: &str, is_nullable: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let object = self.object(owner, frame)?;
        if !is_nullable || self.block.is_none() {
            return Ok(object);
        }

        self.check_value(&object, |_, object| format!("{object} = Null"), &format!("Call to a member function {name}() on null"), frame, at)
    }

    fn inline_function(
        &mut self,
        environment: Rc<Environment>,
        owner: String,
        arguments: &[Argument],
        leaves: bool,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let object = if owner == WORKFLOW_OBJECT {
            None
        } else {
            let object = self.slot(frame, "this");
            self.store(&object, &owner, at)?;
            Some(object)
        };
        let function = environment.function.clone();
        let Some(values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        if leaves {
            self.catch = NO_CATCH.into();
        }

        self.inline(environment, &values, object.as_ref(), frame, at, Link::Call)
    }

    fn pure_method(&mut self, class: &str, method: &Rc<Function>, owner: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if frame.runs(method) {
            return unsupported(at, "recursion");
        }
        let environment = self.types.call(class, method, arguments, &frame.environment)?;
        let Some(values) = self.arguments(&environment.scope, method, arguments, frame, at)? else { return Ok(NULL.into()) };
        let called = Frame::new(environment, frame.routine, Link::Call, Some(frame.clone()));
        called.bindings.borrow_mut().extend(values);
        called.bindings.borrow_mut().insert("this".into(), owner.into());

        self.pure_body(&method.body, &[], &Rc::new(called))
    }

    fn pure_body(&mut self, statements: &[Statement], following: &[Statement], frame: &Rc<Frame>) -> Result<String> {
        let Some((statement, rest)) = statements.split_first() else {
            return if following.is_empty() { self.pure_return(None, frame, &frame.environment.function.at) } else { self.pure_body(following, &[], frame) };
        };
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(&statement.at)) };
        match &statement.kind {
            StatementKind::Return(value) => self.pure_return(value.as_ref(), frame, &statement.at),
            StatementKind::Nothing => self.pure_body(rest, following, frame),
            StatementKind::Expression(value) => {
                self.expression(value, frame)?;
                self.pure_body(rest, following, frame)
            }
            StatementKind::If { clauses, otherwise }
                if clauses.len() == 1
                    && let Some(truth) = self.types.absent_test(&clauses[0].0, &frame.environment)? =>
            {
                let body = if truth { &clauses[0].1 } else { otherwise };
                self.pure_body(&[body.as_slice(), rest].concat(), following, frame)
            }
            StatementKind::If { clauses, otherwise } if clauses.len() == 1 && !has_return(statement) => {
                let (condition, body) = &clauses[0];
                let condition = self.truth(condition, frame)?;
                let then = Rc::new((**frame).clone());
                self.pure_body(body, &[], &then)?;
                let other = Rc::new((**frame).clone());
                self.pure_body(otherwise, &[], &other)?;
                let (then, other) = (then.bindings.borrow(), other.bindings.borrow());
                let mut names: Vec<_> = then.keys().filter(|name| other.contains_key(*name)).collect();
                names.sort();
                let mut definitions = vec![];
                let mut merged = HashMap::new();
                for name in names {
                    let (value, alternative) = (&then[name], &other[name]);
                    if value == alternative {
                        merged.insert(name.clone(), value.clone());
                        continue;
                    }
                    let local = self.fresh("local");
                    definitions.push(format!("{local} == IF {condition} THEN {value} ELSE {alternative}"));
                    merged.insert(name.clone(), local);
                }
                *frame.bindings.borrow_mut() = merged;
                let rest = self.pure_body(rest, following, frame)?;
                Ok(definitions.iter().rfold(rest, |body, definition| format!("(LET {definition} IN {body})")))
            }
            StatementKind::If { clauses, otherwise } if clauses.len() == 1 => {
                let (condition, body) = &clauses[0];
                let condition = self.truth(condition, frame)?;
                let following = [rest, following].concat();
                let then = self.pure_body(body, &following, &Rc::new((**frame).clone()))?;
                let otherwise = self.pure_body(otherwise, &following, &Rc::new((**frame).clone()))?;
                Ok(format!("(IF {condition} THEN {then} ELSE {otherwise})"))
            }
            StatementKind::Block(body) => self.pure_body(body, &[rest, following].concat(), frame),
            _ => unsupported(&statement.at, "statement in a condition"),
        }
    }

    fn pure_return(&mut self, value: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let function = frame.environment.function.clone();
        let result = value.map_or_else(|| Ok(NULL.into()), |value| self.expression(value, frame));
        let has_unknown_items = std::mem::take(&mut self.has_unknown_items);
        if let Some(value) = value.filter(|_| self.decides && frame.link == Link::Condition)
            && let kind = self.types.of(value, &frame.environment)?
            && (kind.kind == Kind::Opaque || has_unknown_items)
        {
            let is_bool = kind.kind == Kind::Bool || matches!(&function.result, Some(Hint::Name(name)) if name == "bool");
            let normal = if has_unknown_items { None } else { self.normal_answer(value, frame) };
            let question = Question { text: self.source_text(value), parts: vec![value], normal, lasts: !has_unknown_items };
            let truth = self.guess(&question, frame, &value.at)?;
            return Ok(match kind.class.as_deref() {
                Some("bool" | "true") => truth,
                _ if is_bool => truth,
                None if kind.kind == Kind::Array => format!("(~closure.first /\\ {truth})"),
                None | Some("mixed") => {
                    let normal = self.normal_value(value, frame).and_then(|value| comparison(Operator::Identical, &value, tla::boolean(true)));
                    let text = format!("{} === true", self.operand_text(value));
                    let exact = self.guess(&Question { text, parts: vec![value], normal, lasts: true }, frame, &value.at)?;
                    format!("({truth} /\\ (closure.first => {exact}))")
                }
                Some(_) => format!("(~closure.first /\\ {truth})"),
            });
        }
        let result = result?;
        let Some(hint) = function.result.as_ref().filter(|hint| !matches!(hint, Hint::Name(name) if name == "void")) else {
            return Ok(result);
        };
        if let Some(value) = value
            && self.fits(hint, &self.expression_type(value, &frame.environment)?, &frame.environment.scope)?
        {
            return Ok(result);
        }

        unsupported(at, "return of a value that can fail the return type in a condition")
    }

    fn method(&mut self, owner: &Expr, name: &str, arguments: &[Argument], expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        let holder = self.types.receiver(owner, &Member::Method(name), &frame.environment)?;
        if let Some(value) = api::info::read(self, expression, frame)? {
            return Ok(value);
        }
        if let Some(value) = api::stubs::get(self, owner, &holder, name, arguments, frame, at)? {
            return Ok(value);
        }
        if let Some(class) = &holder.class
            && self.types.is_setter(class, name)?
        {
            for argument in arguments {
                self.check_dropped(&argument.value, frame)?;
            }
            return self.expression(owner, frame);
        }
        if holder.kind == Kind::Null {
            self.expression(owner, frame)?;
            return self.raise("Error", tla::string(&format!("Call to a member function {name}() on null")), frame, at);
        }
        if holder.is_input() && INPUT_METHODS.contains(&name) {
            return self.input_part(owner, name, arguments, &holder, kind, frame);
        }
        if self.types.is_context(&holder) {
            self.expression(owner, frame)?;
            if name == "getHeader" {
                self.assume_unknown("the header of the workflow", at);
                return Ok(OPAQUE.into());
            }
            if name == "isReplaying" {
                self.assume_first_run(expression);
            }
            return self.workflow_method(name, arguments, kind, frame, at);
        }
        if holder.is_opaque() {
            if self.types.is_unknown(&holder)? || holder.class.as_deref() == Some("mixed") {
                return Err(self.unknown_call(at, owner, frame)?);
            }
            if let Some(class) = holder.class.as_ref().filter(|class| self.project.is_own(class))
                && !self.types.is_passive_in(std::slice::from_ref(class), name)?
            {
                return unsupported(at, format_args!("call of {class}::{name}() on an object that the model does not know"));
            }
            if let Some(class) = holder.class.as_ref().filter(|class| is_php_data(class) && kind.is_untyped()) {
                self.passed_to_unknown_code(&[owner], frame)?;
                return self.foreign_call(&format!("{}->{name}", short_name(class)), class, arguments, frame, at);
            }
            if holder.class.as_ref().is_some_and(|class| !self.project.is_own(class)) {
                self.assume_library_call(name, arguments, frame, at)?;
            }
            return self.passed_to_unknown_code(&call_parts(owner, arguments), frame);
        }
        if holder.is_static() {
            self.expression(owner, frame)?;
        }
        match (holder.kind, &holder.class) {
            (Kind::Promise | Kind::Scope, _) if matches!(name, "then" | "catch" | "otherwise" | "finally" | "always") => {
                let promise = self.expression(owner, frame)?;
                let promise = self.promise(promise, &holder);
                let keeps = matches!(name, "finally" | "always");
                let mut success = NULL.into();
                let mut failure = NULL.into();
                let mut classes = None;
                if arguments.is_empty() || arguments.len() > if name == "then" { 2 } else { 1 } {
                    return unsupported(at, "promise callback arguments");
                }
                for (index, argument) in arguments.iter().enumerate() {
                    if name == "then" && matches!(argument.value.node, Node::Null) {
                        continue;
                    }
                    let Some(closure) = self.types.of(&argument.value, &frame.environment)?.closure().cloned() else {
                        return unsupported(at, "promise callback");
                    };
                    let function = &closure.function;
                    let rejected = matches!(name, "catch" | "otherwise") || index == 1;
                    if matches!(name, "catch" | "otherwise")
                        && let Some(class) = function.parameters.first().and_then(caught_class)
                    {
                        classes = Some(self.subclasses(class));
                    }
                    if function.is_generator()
                        || function.parameters.len() > usize::from(!keeps)
                        || function.parameters.iter().any(|p| p.by_reference || p.variadic || rejected && classes.is_none() && !takes_each_error(p))
                        || self.types.returned(&closure)?.kind == Kind::Generator
                    {
                        return unsupported(at, "promise callback");
                    }
                    let (callback, runs) = self.promise_callback(&argument.value, function, &holder.element_or_mixed(), rejected, frame)?;
                    if keeps && runs {
                        success = callback.clone();
                        failure = callback;
                    } else if rejected {
                        failure = callback;
                    } else if !keeps {
                        success = callback;
                    }
                }
                let mut operation = vec![("promise", promise), ("success", success), ("failure", failure), ("keeps", tla::boolean(keeps).into())];
                operation.extend(classes.map(|classes| ("classes", classes)));
                self.call("then", operation, frame, at)
            }
            (Kind::Activity, None) if !holder.classes.is_empty() => {
                let stub = self.slot(frame, "stub");
                let value = self.expression(owner, frame)?;
                self.store(&stub, &value, at)?;
                self.call_one_of(&holder.classes, &stub, (name, arguments), &holder.options, frame, at)
            }
            (Kind::Activity, Some(class)) => self.call_activity(class, name, arguments, &holder.options, frame, at),
            (Kind::Activity, None) if name == "execute" && holder.options.local => unsupported(at, "untyped activity stub with LocalActivityOptions"),
            (Kind::Activity, None) if name == "execute" => self.execute_activity(arguments, holder.options, kind, frame, at),
            (Kind::Child, None) => {
                let stub = format!("{}.object", self.expression(owner, frame)?);
                let workflow = holder.options.workflow.clone().unwrap_or_default();
                match name {
                    "signal" => {
                        let signal = self.name_argument(arguments, "name", frame, at)?;
                        let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
                        self.signal_child(stub, &signal, payload, NULL.into(), frame, at)
                    }
                    "getExecution" => Ok(format!("[promise |-> {}.heap[{stub}].execution]", self.state())),
                    "getChildWorkflowType" => Ok(tla::string(&workflow)),
                    "getOptions" => Ok(OPAQUE.into()),
                    "getResult" => {
                        self.record_results(&workflow, kind, at)?;
                        self.throwable("TypeError")?;
                        self.types.learn_message("TypeError");
                        self.call("childResult", vec![("stub", stub)], frame, at)
                    }
                    "start" => {
                        let payload = self.payload(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
                        self.start_child(&workflow, vec![("args", payload), ("stub", stub), ("result", "FALSE".into())], holder.options.clone(), frame, at)
                    }
                    _ => {
                        let payload = self.array_payload(argument(arguments, 0, "args"), frame)?;
                        self.record_results(&workflow, kind, at)?;
                        self.start_child(&workflow, vec![("args", payload), ("stub", stub), ("result", "TRUE".into())], holder.options.clone(), frame, at)
                    }
                }
            }
            (Kind::Child, Some(class)) => {
                let stub = format!("{}.object", self.expression(owner, frame)?);
                let workflow = self.project.workflow(class)?;
                let signal = workflow.signals.iter().find(|(_, method)| method == name);
                let unstarted = misuse::absent_workflow_method(class, name);
                let started = misuse::absent_child_signal(class, name, &workflow);
                if workflow.handler != name && signal.is_none() {
                    self.values(arguments, frame)?;
                    let is_unstarted = format!("{}.heap[{stub}].id = 0", self.state());
                    return self.choose(
                        &is_unstarted,
                        &mut |compiler| compiler.misuse(misuse::BAD_METHOD_CALL, &unstarted, frame, at),
                        &mut |compiler| compiler.misuse(misuse::BAD_METHOD_CALL, &started, frame, at),
                        frame,
                        at,
                    );
                }
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                if let Some((signal, _)) = signal.filter(|_| workflow.handler != name) {
                    let missing = self.bad_call_message(&unstarted, at)?;
                    return self.signal_child(stub, signal, payload, missing, frame, at);
                }
                self.record_results(&workflow.name, kind, at)?;
                let again = self.bad_call_message(&started, at)?;
                let operation = vec![("args", payload), ("stub", stub), ("result", "TRUE".into()), ("again", again)];
                self.start_child(&workflow.name, operation, holder.options, frame, at)
            }
            (Kind::External, Some(class)) => {
                let workflow = self.project.workflow(class)?;
                let Some((signal, _)) = workflow.signals.iter().find(|(_, method)| method == name) else {
                    self.values(arguments, frame)?;
                    return self.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_external_signal(class, name), frame, at);
                };
                let target = self.expression(owner, frame)?;
                let place = self.slot(frame, "stub");
                self.store(&place, &target, at)?;
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                self.reach_external(
                    "signalExternal",
                    signal,
                    vec![("workflow", self.load(&place)), ("name", tla::string(signal)), ("args", payload)],
                    frame,
                    at,
                )
            }
            (Kind::External, None) => {
                let target = self.expression(owner, frame)?;
                if name == "getExecution" {
                    return Ok(OPAQUE.into());
                }
                let place = self.slot(frame, "stub");
                self.store(&place, &target, at)?;
                if name == "cancel" {
                    self.values(arguments, frame)?;
                    self.replay_errors.push(Error::refused(at, "Unsupported comparison of the cancel of an external workflow", &CANNOT_CHECK));
                    return self.reach_external("cancelExternal", CANCEL_EXTERNAL, vec![("workflow", self.load(&place))], frame, at);
                }
                let signal = self.name_argument(arguments, "name", frame, at)?;
                let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
                self.reach_external(
                    "signalExternal",
                    &signal,
                    vec![("workflow", self.load(&place)), ("name", tla::string(&signal)), ("args", payload)],
                    frame,
                    at,
                )
            }
            (Kind::Nexus, Some(class)) => {
                let Some((operation, _)) = self.project.nexus_operation(class, name)? else {
                    self.values(arguments, frame)?;
                    return self.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_operation(class, name), frame, at);
                };
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                let mut options = holder.options;
                if options.service == OperationId::Generated {
                    options.service = OperationId::Explicit(self.project.nexus_service(at, class)?);
                }
                self.start_nexus(&operation, (payload, arguments.len()), options, kind, frame, at)
            }
            (Kind::Nexus, None) => self.execute_nexus(arguments, holder.options, kind, frame, at),
            (Kind::NexusHandle, _) => {
                let mut handle = self.expression(owner, frame)?;
                if holder.nullable && !self.pure {
                    let message = format!("Call to a member function {name}() on null");
                    handle = self.check_value(&handle, |_, handle| format!("{handle} = Null"), &message, frame, at)?;
                }
                Ok(if name == "getResult" { format!("[promise |-> {handle}.promise]") } else { format!("{handle}.token") })
            }
            (Kind::ContinueAsNew, Some(class)) => {
                let workflow = self.project.workflow(class)?;
                if workflow.handler != name {
                    self.values(arguments, frame)?;
                    return self.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_workflow_method(class, name), frame, at);
                }
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                let name = workflow.name;
                self.call("continueAsNew", vec![("name", tla::string(&name)), ("args", payload)], frame, at)
            }
            (Kind::Logger, _) => {
                self.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
                Ok(NULL.into())
            }
            (Kind::Deferred, _) if name == "promise" => Ok(format!("[promise |-> {}.deferred]", self.expression(owner, frame)?)),
            (Kind::Deferred, _) if name == "resolve" && arguments.len() == 1 => {
                let value = self.types.of(&arguments[0].value, &frame.environment)?;
                if value.is_opaque() {
                    return unsupported(at, "value that the model does not know in Deferred::resolve()");
                }
                if value.is(&[Kind::Promise, Kind::Scope]) {
                    return unsupported(at, "promise in Deferred::resolve()");
                }
                let values = self.operands(&[owner, &arguments[0].value], frame)?;
                self.call("resolve", vec![("promise", format!("{}.deferred", values[0])), ("value", values[1].clone())], frame, at)
            }
            (Kind::Promise, _) if name == "cancel" => api::promises::cancel(self, owner, &holder, frame, at),
            (Kind::Scope, _) if name == "isDetached" => api::scopes::is_detached(self, owner, frame),
            (Kind::Scope, _) if name == "onCancel" => api::scopes::on_cancel(self, owner, arguments, frame, at),
            (Kind::Scope, _) if name == "isCancelled" => {
                let scope = self.expression(owner, frame)?;
                Ok(format!("{}.scopes[{scope}.scope].cancelled", self.state()))
            }
            (Kind::Scope, _) if name == "cancel" => {
                let scope = self.expression(owner, frame)?;
                let reason = argument(arguments, 0, "reason").map_or_else(|| Ok(NULL.into()), |reason| self.expression(reason, frame))?;
                self.call("cancel", vec![("scope", format!("{scope}.scope")), ("reason", reason)], frame, at)
            }
            (Kind::Throwable, _) if let Some(getter) = getters::find(name) => getters::translate(self, getter, owner, &holder, frame, at),
            (Kind::Throwable, _) if kind.is_opaque() => {
                if name == "getMessage"
                    && let Node::Method { owner, name, .. } = &owner.node
                    && name == "getPrevious"
                {
                    let error = self.expression(owner, frame)?;
                    let failures = self.subclasses(FAILURE);
                    self.ask_getter("getMessage");
                    return Ok(format!("CauseMessage({error}, {failures})"));
                }
                if name == "getMessage" {
                    let error = self.expression(owner, frame)?;
                    let failures = self.subclasses(FAILURE);
                    return Ok(format!(r#"(LET error == {error} IN IF error.class \in {failures} THEN Opaque ELSE error.message)"#));
                }
                Ok(OPAQUE.into())
            }
            (Kind::Throwable, _) if matches!(name, "getEndpoint" | "getService" | "getOperation" | "getOperationToken") => {
                let error = self.expression(owner, frame)?;
                let field = match name {
                    "getEndpoint" => "endpoint",
                    "getService" => "service",
                    "getOperation" => "operation",
                    _ => "operationToken",
                };
                Ok(format!("{error}.{field}"))
            }
            (Kind::Throwable, _) => {
                let values = self.operands(&call_parts(owner, arguments), frame)?;
                Ok(match name {
                    "getMessage" => format!("{}.message", values[0]),
                    "getPrevious" => {
                        failures::cause(self, owner, &values[0], frame)?;
                        format!("{}.previous", values[0])
                    }
                    _ => NULL.into(),
                })
            }
            (Kind::Object, Some(class)) if !self.project.is_own(class) && kind.is(&[Kind::Activity, Kind::Child]) => {
                self.passed_to_unknown_code(&call_parts(owner, arguments), frame)
            }
            (Kind::Enum, Some(class)) if !holder.nullable && self.project.method(class, name)?.is_some() => {
                let owner = self.expression(owner, frame)?;
                self.user_method(class, name, owner, arguments, frame, at)
            }
            (Kind::Object, Some(class)) => {
                let owner = self.receiver(owner, name, holder.nullable, frame, at)?;
                self.user_method(class, name, owner, arguments, frame, at)
            }
            _ if self.types.has_unknown_result(&holder, name)? => {
                self.assume_unknown(&format!("the result of {name}()"), at);
                self.passed_to_unknown_code(&call_parts(owner, arguments), frame)
            }
            _ => unsupported(at, format_args!("method {name}() of the type {}", holder.kind)),
        }
    }

    pub fn register(&mut self, kind: &'static str, is_dynamic: bool, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if frame.environment.class != self.workflow {
            return unsupported(at, "registration of a handler in an object that is not the workflow");
        }
        self.writable(at)?;
        let label = if kind == "query" { "queryType" } else { "name" };
        let name = match argument(arguments, 0, label).filter(|_| !is_dynamic) {
            None => None,
            Some(name) => {
                if self.types.of(name, &frame.environment)?.kind != Kind::String {
                    return unsupported(at, "registration of a handler with a name that the model does not know");
                }
                let known = self.project.text(name, &frame.environment.scope).ok();
                if known.as_ref().is_some_and(|known| known.starts_with(RESERVED)) {
                    return unsupported(at, format_args!("registration of a handler with a name that starts with {RESERVED}"));
                }
                Some((self.expression(name, frame)?, known))
            }
        };
        let position = usize::from(!is_dynamic);
        let Some(handler) = argument(arguments, position, "handler") else {
            return unsupported(at, "registration without a handler");
        };
        let validator = argument(arguments, position + 1, "validator").filter(|validator| !matches!(validator.node, Node::Null));
        let (handlers, validators) = if kind == "query" {
            (self.query_site(name.as_ref().and_then(|(_, known)| known.clone()), is_dynamic, handler, frame)?, tla::sequence([]))
        } else {
            let options = self.types.options;
            let messages = if kind == "signal" { &options.signals } else { &options.updates };
            let known = name.as_ref().and_then(|(_, known)| known.as_ref());
            let deliveries: Vec<_> = crate::model::variants(messages).filter(|(name, _)| known.is_none_or(|known| known == *name)).collect();
            let mut handlers = vec![];
            let mut validators = vec![];
            for (name, arguments) in deliveries {
                let delivery = Registered { kind, name, arguments, is_dynamic };
                let entry = |closure: String| tla::record(&[("message", crate::model::message(name, arguments)), ("closure", closure)]);
                handlers.push(entry(self.registered(handler, &delivery, frame)?));
                if let Some(validator) = validator {
                    validators.push(entry(self.registered(validator, &Registered { kind: VALIDATOR, ..delivery }, frame)?));
                }
            }
            (tla::sequence(handlers), tla::sequence(validators))
        };
        let called = if is_dynamic { format!("dynamic{}{}", kind[..1].to_uppercase(), &kind[1..]) } else { kind.into() };
        let name = name.map_or_else(|| NULL.into(), |(name, _)| name);
        let operation = vec![("kind", tla::string(&called)), ("name", name), ("handlers", handlers), ("validators", validators)];
        self.call("register", operation, frame, at)?;

        Ok(OPAQUE.into())
    }

    fn start_registration(&mut self, function: &Rc<Function>, kind: &'static str, at: &At) -> Result<()> {
        let active = (Rc::as_ptr(function), kind);
        if self.registering.contains(&active) {
            return unsupported(at, "handler that registers itself");
        }
        self.registering.push(active);

        Ok(())
    }

    fn end_registration(&mut self) {
        self.registering.pop();
    }

    fn add_query_site(&mut self, site: QuerySite) -> usize {
        self.query_sites.push(site);

        self.query_sites.len()
    }

    fn registered(&mut self, callback: &Expr, delivery: &Registered, frame: &Rc<Frame>) -> Result<String> {
        let at = &callback.at;
        match from_callable(callback) {
            Some(Node::Closure(function)) => {
                let mut values = vec!["c".to_string()];
                for name in self.captures(&function, Some(frame))? {
                    values.push(self.captured(&name, &function, frame, at)?);
                }
                let home = self.closure_home(delivery.is_dynamic, frame);
                self.registered_routine(&function, values, delivery, &home, Some(frame), at)
            }
            Some(Node::MethodReference { owner, name }) => {
                let method = self.handler_method(&owner, &name, delivery.is_dynamic, frame, at)?;
                let values = ["0".to_string()].into_iter().chain(method.owner).collect();
                self.registered_routine(&method.function, values, delivery, &method.home, None, at)
            }
            _ => {
                let kind = self.types.of(callback, &frame.environment)?;
                if kind.kind != Kind::Closure || kind.nullable || kind.closures.is_empty() {
                    return unsupported(at, "handler that the model does not know");
                }
                let closure = self.expression(callback, frame)?;
                let mut cases = vec![];
                for creation in self.creations(&kind, at)? {
                    let (function, home) = self.created_handler(&creation, delivery.is_dynamic, at);
                    let (_, captures, entry, creator) = creation;
                    let mut values = vec![if creator.is_some() { "given.up".to_string() } else { "0".into() }];
                    let captures = captures.iter().filter(|_| creator.is_some() || home.has_owner);
                    values.extend(captures.map(|name| format!("given.vars.{}", tla::identifier(name))));
                    let routine = self.registered_routine(&function, values, delivery, &home, creator.as_ref(), at)?;
                    cases.push(format!("given.pc = {} -> {routine}", tla::string(&entry)));
                }
                Ok(format!("(LET given == {closure} IN CASE {})", cases.join(" [] ")))
            }
        }
    }

    fn creations(&self, kind: &Type, at: &At) -> Result<Vec<Creation>> {
        let mut created = vec![];
        for environment in &kind.closures {
            let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &environment.function)) else {
                return unsupported(at, "registration of a closure before the code that creates it");
            };
            for (entry, creator) in literal.entries.iter().zip(&literal.creators) {
                created.push((environment.clone(), literal.captures.clone(), entry.clone(), creator.clone()));
            }
        }

        Ok(created)
    }

    fn registered_environment(
        &self,
        function: &Rc<Function>,
        delivery: &Registered,
        home: &Home,
        creator: Option<&Rc<Frame>>,
        at: &At,
    ) -> Result<Rc<Environment>> {
        if function.is_static && mentions_this(function) {
            return unsupported(at, "$this in a static closure");
        }
        if !self.keeps_private_members(function, delivery, creator)? {
            return unsupported(at, "handler that uses a private member of a parent class, because the SDK binds it to the class of the workflow");
        }
        let input = Rc::new(received(delivery.kind, function, delivery.arguments));
        let parameters = if delivery.is_dynamic {
            let needed = function.parameters.iter().skip(2).any(|parameter| parameter.default.is_none() && !parameter.variadic);
            let accepts = |position: usize, names: &[&str]| {
                function.parameters.get(position).is_none_or(|parameter| {
                    !parameter.variadic && parameter.hint.as_ref().is_none_or(|hint| matches!(hint, Hint::Name(name) if names.contains(&name.as_str())))
                })
            };
            if needed || !accepts(0, &["string", "mixed"]) || !accepts(1, &[VALUES_INTERFACE, ENCODED_VALUES, "mixed"]) {
                return unsupported(at, "dynamic handler with parameters that are not the name and the values of the message");
            }
            let kinds = [Kind::String.into(), Type::input(Some(Rc::new(delivery.arguments.to_vec())))];
            function.parameters.iter().map(|parameter| parameter.name.clone()).zip(kinds).collect()
        } else {
            self.entry_parameters(function, delivery.arguments)?
        };
        let keeps_references = delivery.is_dynamic
            || creator.is_none_or(|creator| {
                let function = &creator.environment.function;
                function.is_generator() && self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, function))
            });
        if !keeps_references && function.uses.iter().any(|item| item.by_reference) {
            return unsupported(at, "by-reference capture in a handler that the workflow method does not create, because each call gets its own copy");
        }
        let environment = handler_environment(function, home, creator, parameters);
        environment.input.replace(Some(input));

        Ok(environment)
    }

    fn registered_values(&mut self, function: &Function, delivery: &Registered, scope: &str) -> Result<Vec<String>> {
        if !delivery.is_dynamic {
            return self.entry_values(&self.workflow.clone(), function, delivery.arguments);
        }
        let mut values = vec![tla::string(delivery.name), OPAQUE.into()];
        for parameter in function.parameters.iter().skip(2) {
            values.push(match &parameter.default {
                Some(default) => self.constant(default, scope)?,
                None => tla::sequence([]),
            });
        }
        values.truncate(function.parameters.len());

        Ok(values)
    }

    fn registered_routine(
        &mut self,
        function: &Rc<Function>,
        mut values: Vec<String>,
        delivery: &Registered,
        home: &Home,
        creator: Option<&Rc<Frame>>,
        at: &At,
    ) -> Result<String> {
        let environment = self.registered_environment(function, delivery, home, creator, at)?;
        values.extend(self.registered_values(function, delivery, &home.scope)?);
        let named = [Value::String(delivery.name.into())];
        let arguments = if delivery.is_dynamic { &named } else { delivery.arguments };
        let initialization = Initialization {
            class: &home.class,
            handler: function,
            arguments,
            constructs: false,
            swallows: delivery.kind != VALIDATOR,
            wraps: !delivery.is_dynamic,
        };
        self.start_registration(function, delivery.kind, at)?;
        let library_call = self.library_call.take();
        let is_plain = delivery.is_dynamic && delivery.kind == VALIDATOR;
        let routine = self.routine(environment, creator, true, home.has_owner, (!is_plain).then_some(&initialization));
        self.library_call = library_call;
        self.end_registration();

        Ok(format!("{}({})", routine?, values.join(", ")))
    }

    fn uses_private(&self, function: &Function, scope: &str) -> Result<bool> {
        let mut names = vec![];
        for statement in &function.body {
            statement.any(&mut |node| {
                match node {
                    Node::Property { name, .. } | Node::Method { name, .. } | Node::StaticMethod { name, .. } => names.push(name.clone()),
                    Node::Closure(_) => names.push(String::new()),
                    _ => {}
                }
                false
            });
        }
        let Some(class) = self.project.find(scope)? else { return Ok(true) };
        let is_private = |name: &String| {
            name.is_empty()
                || class.properties.iter().any(|property| property.name == *name && property.is_private)
                || class.methods.iter().any(|method| method.name.eq_ignore_ascii_case(name) && method.is_private)
        };

        Ok(names.iter().any(is_private))
    }

    fn query_site(&mut self, name: Option<String>, is_dynamic: bool, callback: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let at = &callback.at;
        let (up, vars, sites) = match from_callable(callback) {
            Some(Node::Closure(function)) => {
                let captures = self.captures(&function, Some(frame))?;
                let mut vars = vec![];
                for name in &captures {
                    vars.push((name.clone(), self.captured(name, &function, frame, at)?));
                }
                let home = self.closure_home(is_dynamic, frame);
                ("c".to_string(), tla::fields(&vars), vec![(function, home, captures, String::new(), Some(frame.clone()))])
            }
            Some(Node::MethodReference { owner, name: method }) => {
                let Method { function, home, owner } = self.handler_method(&owner, &method, is_dynamic, frame, at)?;
                let vars: Vec<_> = owner.into_iter().map(|owner| ("this".to_string(), owner)).collect();
                let captures = vars.iter().map(|(name, _)| name.clone()).collect();
                ("0".into(), tla::fields(&vars), vec![(function, home, captures, String::new(), None)])
            }
            _ => {
                let kind = self.types.of(callback, &frame.environment)?;
                if kind.kind != Kind::Closure || kind.nullable || kind.closures.is_empty() {
                    return unsupported(at, "handler that the model does not know");
                }
                let closure = self.expression(callback, frame)?;
                let mut sites = vec![];
                for creation in self.creations(&kind, at)? {
                    let (function, home) = self.created_handler(&creation, is_dynamic, at);
                    let (_, captures, entry, creator) = creation;
                    sites.push((function, home, captures, entry, creator));
                }
                (format!("{closure}.up"), format!("{closure}.vars"), sites)
            }
        };
        if sites.iter().any(|(function, ..)| is_unbound(function)) {
            return unsupported(at, "query handler that PHP cannot bind to the workflow, because the SDK answers each query with an error");
        }
        let mut numbers = vec![];
        for (function, home, captures, entry, creator) in sites {
            let number = self.add_query_site(QuerySite { name: name.clone(), is_dynamic, function, home, captures, creator });
            numbers.push((entry, number));
        }
        let site = match &numbers[..] {
            [(_, number)] => number.to_string(),
            _ => {
                let closure = self.expression(callback, frame)?;
                let cases: Vec<_> = numbers.iter().map(|(entry, number)| format!("{closure}.pc = {} -> {number}", tla::string(entry))).collect();
                format!("(CASE {})", cases.join(" [] "))
            }
        };

        Ok(tla::record(&[("site", site), ("up", up), ("vars", vars)]))
    }

    pub fn registered_query(&mut self, name: &str, arguments: &[Value], is_dynamic: bool) -> Result<String> {
        let mut cases = vec![];
        for number in 0..self.query_sites.len() {
            let QuerySite { name: known, is_dynamic: takes_each, function, home, captures, creator } = &self.query_sites[number];
            if *takes_each != is_dynamic || known.as_ref().is_some_and(|known| known != name) {
                continue;
            }
            let (function, home, captures, creator) = (function.clone(), home.clone(), captures.clone(), creator.clone());
            let delivery = Registered { kind: "query", name, arguments, is_dynamic };
            let environment = self.registered_environment(&function, &delivery, &home, creator.as_ref(), &function.at)?;
            let values = self.registered_values(&function, &delivery, &home.scope)?;
            let link = if creator.is_some() { Link::Condition } else { Link::None };
            let frame = Frame::new(environment, creator.as_ref().map_or(0, |creator| creator.routine), link, creator);
            let held = captures.iter().map(|name| (name.clone(), format!("closure.vars.{}", tla::identifier(name))));
            self.bind_values(&frame, &held.collect::<Vec<_>>());
            frame.bindings.borrow_mut().extend(function.parameters.iter().map(|parameter| parameter.name.clone()).zip(values));
            cases.push(format!("closure.site = {} -> {}", number + 1, self.query_value(name, frame)?));
        }

        Ok(if cases.is_empty() { NULL.into() } else { format!("CASE {}", cases.join(" [] ")) })
    }

    fn input_part(&mut self, owner: &Expr, name: &str, arguments: &[Argument], input: &Type, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &owner.at;
        self.follow_input(owner);
        self.expression(owner, frame)?;
        let Some(values) = &input.values else {
            self.types.learn_unknown_input();
            self.assume_unknown(&format!("the result of {name}()"), at);
            return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        };
        if name == "count" {
            return Ok(values.len().to_string());
        }
        if name == "isEmpty" {
            return Ok(tla::boolean(values.is_empty()).into());
        }
        let declared = if name == "getValues" { Kind::Mixed.into() } else { self.types.payload_type(arguments, &frame.environment)? };
        let decodes = |value: &Value| match declared.kind {
            Kind::Mixed => !has_object(value),
            Kind::Null => true,
            Kind::Array => value.is_array() || value.is_object(),
            Kind::Int => value.is_i64(),
            Kind::String => value.is_string(),
            Kind::Bool => value.is_boolean() && declared.class.is_none(),
            _ => false,
        };
        let check = |value: &Value| if decodes(value) { Ok(()) } else { unsupported(at, format_args!("{name}() of the value {value} with this type")) };
        if name == "getValues" {
            values.iter().try_for_each(check)?;
            return Ok(tla::literal(&Value::Array(values.to_vec())));
        }
        let Some(index) = argument(arguments, 0, "index") else { return unsupported(at, "getValue() without an index") };
        if let Ok(position) = self.project.evaluate(index, &frame.environment.scope) {
            let Some(position) = position.as_u64() else { return unsupported(at, "getValue() with this index") };
            return match values.get(position as usize) {
                Some(_) if declared.kind == Kind::Null => Ok(NULL.into()),
                Some(value) if declared.kind == Kind::Object && !self.pure => {
                    let place = self.slot(frame, "object");
                    self.source = "\"arguments\", \"signals\" or \"updates\"";
                    self.hydrate(declared.class.as_deref().unwrap_or_default(), value, "value of getValue()", &place, at, frame)
                }
                Some(value) => check(value).map(|()| tla::literal(value)),
                None if position == 0 && declared.is(&[Kind::Mixed, Kind::Null]) => Ok(NULL.into()),
                None => self.raise("OutOfBoundsException", tla::string(&format!("Index {position} is out of bounds.")), frame, at),
            };
        }
        if self.types.of(index, &frame.environment)?.kind != Kind::Int || kind.is_opaque() {
            return unsupported(at, "getValue() with an index that the model does not know");
        }
        values.iter().try_for_each(check)?;
        let index = self.expression(index, frame)?;
        let list = tla::literal(&Value::Array(values.to_vec()));
        if self.pure {
            return unsupported(at, "getValue() with a variable index in a condition");
        }
        let place = self.slot(frame, "index");
        self.store(&place, &index, at)?;
        let (failed, read) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{} \\in 0..{}", self.load(&place), values.len() as i64 - 1), &read, &failed, &failed, at)?;
        self.raise("OutOfBoundsException", OPAQUE.into(), frame, at)?;
        self.jump(&read, &read, at)?;

        Ok(format!("{list}[{} + 1].value", self.load(&place)))
    }

    fn method_closure(&mut self, kind: &Type, owner: String, at: &At) -> Result<String> {
        self.writable(at)?;
        let Some(environment) = kind.closure() else {
            return unsupported(at, "callable");
        };
        let binds_this = owner != WORKFLOW_OBJECT;
        let mut values = vec!["0".to_string()];
        values.extend(binds_this.then_some(owner));
        values.extend(self.defaults(&environment.function, &environment.scope)?);
        let routine = self.routine(environment.clone(), None, false, binds_this, None)?;
        self.remember(&environment.function, binds_this.then(|| "this".to_string()).into_iter().collect(), &routine, None);

        Ok(format!("{routine}({})", values.join(", ")))
    }

    fn remember(&mut self, function: &Rc<Function>, captures: Vec<String>, routine: &str, creator: Option<&Rc<Frame>>) {
        let entry = routine.trim_start_matches("New_").to_string();
        match self.literals.iter_mut().find(|literal| Rc::ptr_eq(&literal.function, function)) {
            Some(literal) => {
                literal.entries.push(entry);
                literal.creators.push(creator.cloned());
            }
            None => self.literals.push(Literal { function: function.clone(), captures, entries: vec![entry], creators: vec![creator.cloned()] }),
        }
    }

    fn user_method(&mut self, class: &str, name: &str, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        self.method_call(class, &self.project.method_at(at, class, name)?, owner, arguments, frame, at)
    }

    fn method_call(&mut self, class: &str, method: &Rc<Function>, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if method.is_generator() {
            let binds_this = owner != WORKFLOW_OBJECT;
            let is_split = binds_this && self.splits(arguments, frame);
            let owner = self.hold(owner, is_split, frame, at)?;
            let Some(values) = self.arguments(&self.project.scope(class, method)?, method, arguments, frame, at)? else { return Ok(NULL.into()) };
            self.writable(at)?;
            if method.parameters.iter().any(|parameter| parameter.by_reference) {
                return unsupported(at, "parameter by reference of a generator that runs later");
            }
            let running = self.running_entry(class, method, frame);
            if running.is_none() && frame.runs(method) {
                return unsupported(at, "recursion");
            }
            let environment = self.types.call(class, method, arguments, &frame.environment)?;
            let routine = match running {
                Some(entry) => format!("New_{entry}"),
                None => self.routine(environment, None, false, binds_this, None)?,
            };
            let owner = self.held(&owner);
            let passed = ["0".to_string()].into_iter().chain(binds_this.then_some(owner)).chain(values.into_iter().map(|(_, value)| value));
            return Ok(format!("{routine}({})", passed.collect::<Vec<_>>().join(", ")));
        }
        if self.pure {
            return self.pure_method(class, method, &owner, arguments, frame, at);
        }

        match self.attempt(frame, &mut |compiler| compiler.pure_method(class, method, &owner, arguments, frame, at)) {
            Some(value) => Ok(value),
            None => self.inline_method(class, method, owner, arguments, frame, at),
        }
    }

    fn call_activity(&mut self, class: &str, name: &str, arguments: &[Argument], options: &StubOptions, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.project.has_no_activity(at, class, name)? {
            self.values(arguments, frame)?;
            return self.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_activity(class, name), frame, at);
        }
        let (activity, _, local) = self.project.activity(at, class, name)?;
        if local && !options.local {
            return unsupported(at, format_args!("local activity {class} with options that are not LocalActivityOptions"));
        }
        if !local && options.local {
            return unsupported(at, format_args!("activity {class} without #[LocalActivityInterface] with LocalActivityOptions"));
        }
        let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
        for argument in arguments {
            let origin = self.origin(&argument.value, &self.types.of(&argument.value, &frame.environment)?);
            self.record_origin(format!("{OPERATION_ORIGIN}{activity}"), origin);
        }

        let kind = self.types.activity_result(at, class, name)?;
        let options = retries::with_attribute(self.project, class, name, options.clone())?;
        self.start_activity(&activity, payload, options, &kind, frame, at)
    }

    fn call_one_of(
        &mut self,
        classes: &[String],
        stub: &Place,
        call: (&str, &[Argument]),
        options: &StubOptions,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let [class, others @ ..] = classes else { return Ok(NULL.into()) };
        let (name, arguments) = call;
        if others.is_empty() {
            return self.call_activity(class, name, arguments, options, frame, at);
        }
        let test = format!("{} = {}", self.load(stub), tla::string(class));

        self.choose(
            &test,
            &mut |compiler| compiler.call_activity(class, name, arguments, options, frame, at),
            &mut |compiler| compiler.call_one_of(others, stub, call, options, frame, at),
            frame,
            at,
        )
    }

    fn execute_activity(&mut self, arguments: &[Argument], options: StubOptions, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let name = self.name_argument(arguments, "name", frame, at)?;
        let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;

        self.start_activity(&name, payload, options, kind, frame, at)
    }

    fn name_argument(&self, arguments: &[Argument], name: &str, frame: &Frame, at: &At) -> Result<String> {
        match argument(arguments, 0, name) {
            Some(Expr { node: Node::Property { owner, name, .. }, .. })
                if let Some(name) = api::info::type_name(self, &self.types.of(owner, &frame.environment)?, name)? =>
            {
                Ok(name)
            }
            Some(value) => self.project.text(value, &frame.environment.scope),
            None => Err(Error::at(at, format!("The argument ${name} has no value"))),
        }
    }

    pub(crate) fn ask_getter(&mut self, name: &str) {
        self.questions.getters.insert(name.into());
    }

    pub(crate) fn show_getter(&mut self, name: &str) {
        self.questions.shown.insert(name.into());
    }

    pub(crate) fn ask_class(&mut self, class: &str) {
        self.questions.classes.insert(class.into());
    }

    pub(crate) fn ask_causes(&mut self) {
        self.questions.causes = true;
    }

    pub(crate) fn ask_causes_of_thrown(&mut self) {
        self.questions.causes_of_thrown = true;
    }

    pub(crate) fn ask_thrown_causes(&mut self) {
        self.questions.throws_causes = true;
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

    pub(crate) fn add_condition(&mut self, name: &str, condition: String) {
        self.conditions.insert(name.into(), condition);
    }

    fn record_limits(&mut self, name: &str, operation: Operation, options: &StubOptions) -> Option<(&'static str, String)> {
        let limits = Limits { operation, ..options.limits.clone() };
        let calls = self.limits.entry(name.into()).or_default();
        let index = calls.iter().position(|known| *known == limits).unwrap_or(calls.len());
        if index == calls.len() {
            calls.push(limits);
        }

        (index > 0).then(|| ("limits", index.to_string()))
    }

    fn record_results(&mut self, name: &str, kind: &Type, at: &At) -> Result<()> {
        let element = kind.element_or_mixed();
        self.result_sites.push((at.clone(), name.into()));
        if element.class.as_deref() == Some(STANDARD_OBJECT) {
            let action = format!("Declare the return type array for {name}, so that the SDK gives an array");
            return Err(Error::refused(
                at,
                format!("Unsupported result of {name} that the SDK gives as an object of the class stdClass"),
                &Action::Do(&action),
            ));
        }
        self.results.entry(name.into()).or_default().push(element.clone());
        if let (Kind::Enum, Some(class)) = (element.kind, &element.class) {
            let cases = self.project.cases(class)?;
            if let Some(value) = self.types.results(name).iter().find(|value| !cases.contains(value) && !(value.is_null() && element.nullable)) {
                return Err(Error::at(at, format!("The result {value} of {name} is not a case of the enum {class}")));
            }
        }

        Ok(())
    }

    fn start_activity(&mut self, name: &str, payload: String, options: StubOptions, kind: &Type, frame: &Frame, at: &At) -> Result<String> {
        if options.cancellation == Some(ACTIVITY_ABANDONS) && !options.local && !options.mixes_local {
            return api::options::refuse_cancellation(self, "Temporal\\Activity\\ActivityOptions", ACTIVITY_ABANDONS, frame, at);
        }
        self.record_results(name, kind, at)?;
        let limits = self.record_limits(name, if options.local { Operation::Local } else { Operation::Activity }, &options);
        if options.mixes_local {
            return unsupported(at, "variable that gets local and other activity stubs");
        }
        if options.local {
            let place = failures::of_a_local_activity(self, name, at);
            return self.call("localActivity", [("name", tla::string(name)), ("args", payload)].into_iter().chain(place).chain(limits).collect(), frame, at);
        }
        if options.mixes_attempts {
            return unsupported(at, "variable that gets activity stubs with different retry limits");
        }
        let mut limit = String::from("<<>>");
        if options.unknown_attempts && self.types.lost_attempts() > 0 {
            self.chooses = true;
            let missing = Missing { give: "a constant retry limit".into(), site: None };
            let choice = self.choice_place(&format!("the retry limit of {name} permits another attempt"), &missing, at);
            limit = format!("<<[event |-> \"choice\"] @@ {choice}>>");
            self.assume(format!(
                "The tool does not know the retry limit of the activity {name} in {}. It checks every count of lost attempts that the option lostAttempts permits.",
                place(at)
            ));
        }
        let attempts = options.attempts.filter(|attempts| *attempts > 0).unwrap_or(0);
        if tla::outside_the_model(&attempts.into()).is_some() {
            return Err(outside_the_range(at));
        }
        if options.cancellation == Some(MIXED_CANCELLATION) {
            return unsupported(at, "cancellation type of an activity");
        }
        let waits = tla::boolean(options.cancellation == Some(ACTIVITY_WAITS));

        let mut fields = vec![("name", tla::string(name)), ("args", payload), ("wait", waits.into()), ("attempts", attempts.to_string()), ("limit", limit)];
        fields.extend(limits);
        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => fields.push(("activityId", tla::string(&id))),
            OperationId::Unknown => fields.push(("activityId", self.unknown_id("activity", at))),
            OperationId::Foreign => self.foreign_ids.push(at.clone()),
        }
        self.call("activity", fields, frame, at)
    }

    fn unknown_id(&mut self, operation: &str, at: &At) -> String {
        self.replay_errors.push(Error::refused(at, format!("The {operation} ID is not constant"), &CANNOT_CHECK));
        self.assume_unknown(&format!("the {operation} ID"), at);

        OPAQUE.into()
    }

    fn reach_external(&mut self, call: &str, name: &str, operation: Vec<(&'static str, String)>, frame: &Frame, at: &At) -> Result<String> {
        self.externals.insert(name.into());
        if !self.types.fails(name) {
            self.assume(format!("The tool assumes that the external workflow in {} exists and is open.", place(at)));
        }

        let limits = self.record_limits(name, Operation::External, &StubOptions::default());
        self.call(call, operation.into_iter().chain(limits).collect(), frame, at)
    }

    fn external_target(&mut self, execution: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let id = match &execution.node {
            Node::New { class, arguments } if class == EXECUTION => argument(arguments, 0, "id"),
            _ => None,
        };
        if id.is_none_or(|id| self.project.text(id, &frame.environment.scope).is_err()) {
            self.replay_errors.push(Error::refused(&execution.at, "The external workflow ID is not constant", &CANNOT_CHECK));
        }
        if let Some(id) = id
            && let Type { kind: Kind::String, nullable: false, .. } = self.types.of(id, &frame.environment)?
        {
            return self.expression(id, frame);
        }
        self.assume_unknown("the external workflow ID", &execution.at);

        self.opaque(&[execution], frame)
    }

    fn signal_child(&mut self, stub: String, signal: &str, payload: String, missing: String, frame: &Frame, at: &At) -> Result<String> {
        self.throwable("BadMethodCallException")?;
        self.externals.insert(signal.into());

        self.call("signalChild", vec![("stub", stub), ("name", tla::string(signal)), ("args", payload), ("missing", missing)], frame, at)
    }

    fn start_child(&mut self, name: &str, mut operation: Vec<(&'static str, String)>, options: StubOptions, frame: &Frame, at: &At) -> Result<String> {
        operation.extend(self.record_limits(name, Operation::Child, &options));
        let cancellation = options.cancellation.unwrap_or(CHILD_TRIES);
        if cancellation == MIXED_CANCELLATION {
            return unsupported(at, "cancellation type of a child workflow");
        }
        if ![CHILD_WAITS, CHILD_TRIES].contains(&cancellation) {
            return api::options::refuse_cancellation(self, "Temporal\\Workflow\\ChildWorkflowOptions", cancellation, frame, at);
        }
        self.results.entry(name.into()).or_default();
        self.children.insert(name.into());
        operation.extend([("name", tla::string(name)), ("wait", tla::boolean(cancellation == CHILD_WAITS).into())]);
        if options.is_abandoned {
            operation.push(("abandoned", tla::boolean(true).into()));
        }
        self.throwable("LogicException")?;

        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => operation.push(("workflowId", tla::string(&id))),
            OperationId::Unknown | OperationId::Foreign => operation.push(("workflowId", self.unknown_id("child workflow", at))),
        }
        self.call("child", operation, frame, at)
    }

    fn execute_nexus(&mut self, arguments: &[Argument], options: StubOptions, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let name = self.name_argument(arguments, "operation", frame, at)?;
        let inputs = argument(arguments, 1, "args");
        let payload = self.array_payload(inputs, frame)?;
        if let Some(headers) = argument(arguments, 3, "nexusHeaders") {
            self.operands(&[headers], frame)?;
        }
        let count = match inputs.map(|inputs| &inputs.node) {
            Some(Node::Array(items)) => items.len(),
            _ => 0,
        };

        self.start_nexus(&name, (payload, count), options, kind, frame, at)
    }

    fn start_nexus(&mut self, name: &str, (payload, inputs): (String, usize), options: StubOptions, kind: &Type, frame: &Frame, at: &At) -> Result<String> {
        let limits = self.record_limits(name, Operation::Nexus, &options);
        let constant = |id, what: &str| match id {
            OperationId::Explicit(text) => Ok(text),
            OperationId::Generated => Ok(String::new()),
            _ => Err(Error::refused(at, format!("The Nexus {what} is not constant"), &CANNOT_CHECK)),
        };
        let endpoint = constant(options.endpoint, "endpoint")?;
        let service = constant(options.service, "service")?;
        let refusal = if endpoint.is_empty() {
            let owner = if service.is_empty() { "this operation".into() } else { format!("service '{service}'") };
            Some(format!(
                "Nexus stub for {owner} has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub()."
            ))
        } else if service.is_empty() {
            Some("Nexus service is empty; call NexusOperationOptions::withService() or pass a #[Service]-annotated interface to newNexusServiceStub()".into())
        } else if name.is_empty() {
            Some("Nexus operation name must be a non-empty string".into())
        } else {
            (inputs > 1).then(|| format!("A Nexus operation accepts at most one input, {inputs} given."))
        };
        if let Some(message) = refusal {
            return self.misuse(misuse::INVALID_NEXUS_ARGUMENT, &message, frame, at);
        }
        let cancellation = usize::try_from(options.cancellation.unwrap_or(0)).ok().and_then(|value| NEXUS_CANCELLATIONS.get(value));
        let Some(cancellation) = cancellation else { return unsupported(at, "cancellation type of a Nexus operation") };
        let element = kind.element_or_mixed();
        let handle = element.kind == Kind::NexusHandle;
        self.record_results(name, if handle { &element } else { kind }, at)?;
        self.throwable(NEXUS_FAILURE)?;
        let mut operation = vec![
            ("name", tla::string(name)),
            ("args", payload),
            ("endpoint", tla::string(&endpoint)),
            ("service", tla::string(&service)),
            ("cancellation", tla::string(cancellation)),
            ("handle", tla::boolean(handle).into()),
        ];
        operation.extend(limits);

        self.call("nexus", operation, frame, at)
    }

    fn static_method(&mut self, class: &str, name: &str, arguments: &[Argument], expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        if let Some(cases) = self.types.enum_cases(at, class, name, &frame.environment)? {
            return self.expression(&cases, frame);
        }
        if let (Some(found), [argument]) = (self.types.enum_lookup(class, name, &frame.environment)?, arguments) {
            return self.enum_case(&found, &argument.value, name.eq_ignore_ascii_case("tryFrom"), frame, at);
        }
        if (class, name) == ("DateInterval", "createFromDateString") {
            self.assume_unknown(&format!("the result of {name}()"), at);
            return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if class == PRELUDE {
            let outer = self.library_call.clone();
            self.library_call.get_or_insert_with(|| at.clone());
            let value = self.library(name, arguments, frame, at).map_err(|error| error.outside(PRELUDE_FILE, at));
            self.library_call = outer;
            return value;
        }
        if is_replaying(&expression.node) {
            self.assume_first_run(expression);
        }
        match class {
            PROMISE if name == "map" => api::promises::map(self, arguments, frame, at),
            PROMISE if name == "reduce" => api::promises::reduce(self, arguments, frame, at),
            PROMISE => self.combinator(name, arguments, frame, at),
            WORKFLOW => self.workflow_method(name, arguments, kind, frame, at),
            _ if self.is_foreign(class, frame)? && (is_php_data(class) && kind.is_untyped() || self.project.has_no_source(class)?) => {
                self.foreign_call(&format!("{}::{name}", short_name(class)), class, arguments, frame, at)
            }
            _ if self.is_foreign(class, frame)? && !self.project.is_own(class) => {
                if self.types.is_unknown(kind)? {
                    return Err(self.unknown_call(at, expression, frame)?);
                }
                self.assume_library_call(name, arguments, frame, at)?;
                self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
            }
            _ if kind.is_opaque() && self.is_foreign(class, frame)? => {
                self.user_method(class, name, NULL.into(), arguments, frame, at)?;
                Ok(OPAQUE.into())
            }
            _ if self.is_foreign(class, frame)? => self.user_method(class, name, NULL.into(), arguments, frame, at),
            _ => {
                let owner = self.read("this", frame, at)?;
                let method = self.project.method_at(at, &self.types.static_class(class, &frame.environment)?, name)?;
                let class = self.types.late_class(class, &method, &frame.environment)?;
                self.method_call(&class, &method, owner, arguments, frame, at)
            }
        }
    }

    fn foreign_call(&mut self, call: &str, class: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let (source, action) = match is_php_data(class) {
            true => ("is a class of PHP that the model does not contain", Action::Run),
            false => ("has no source in the project", INSTALL),
        };
        for argument in arguments {
            let passed = self.types.of(&argument.value, &frame.environment)?;
            if !self.types.is_foreign_data(&passed)? {
                let reason = format!("Unsupported argument of {call}() that is not data: the class {class} {source}");
                return Err(Error::refused(&argument.value.at, reason, &action));
            }
        }
        let place = place(self.shown(at));
        self.assume_no_error(
            format!(
                "The class {class} of the call {call}() in {place} {source}. The model takes the result of the call as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error."
            ),
            format!("the call of {call}() in {place} raises no PHP error"),
        );

        self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
    }

    fn enum_case(&mut self, found: &Class, value: &Expr, gives_null: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let given = self.types.of(value, &frame.environment)?;
        let mut text = self.expression(value, frame)?;
        if given.is_opaque() {
            if !gives_null {
                let call = format!("{}::from()", short_name(&found.name));
                self.assume_safe(&format!("the argument of {call}"), "a case has this value", &call, at);
            }
            return Ok(OPAQUE.into());
        }
        let mut cases = vec![];
        for constant in found.constants.iter().filter(|constant| constant.is_case) {
            let case = Expr { at: at.clone(), node: Node::ClassConstant { class: found.name.clone(), name: constant.name.clone() } };
            let Some(backing) = &constant.value else { continue };
            let backing = self.project.evaluate(backing, &found.name)?;
            if given.nullable || crate::types::of_value(&backing).kind != given.kind {
                return unsupported(&value.at, "argument of from() or tryFrom() that does not have the type of the enum values");
            }
            cases.push((tla::literal(&backing), self.expression(&case, frame)?));
        }
        if !gives_null {
            if self.pure {
                return unsupported(at, "from() of an enum in a condition");
            }
            let place = self.slot(frame, "value");
            self.store(&place, &text, at)?;
            text = self.load(&place);
            let known: Vec<String> = cases.iter().map(|(backing, _)| backing.clone()).collect();
            let (passed, failed) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{text} \\in {{{}}}", known.join(", ")), &passed, &failed, &failed, at)?;
            self.raise("ValueError", OPAQUE.into(), frame, at)?;
            self.types.learn_message("ValueError");
            self.jump(&passed, &passed, at)?;
            text = self.load(&place);
        }

        Ok(cases.iter().rfold(NULL.to_string(), |rest, (backing, case)| format!("(IF {text} = {backing} THEN {case} ELSE {rest})")))
    }

    fn is_foreign(&self, class: &str, frame: &Frame) -> Result<bool> {
        Ok(!is_relative(class) && !self.project.is_a(&frame.environment.class, class)?)
    }

    pub(crate) fn opaque(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        self.operands(expressions, frame)?;
        for expression in expressions {
            self.leaks |= self.types.of(expression, &frame.environment)?.may_hold_known_object();
        }

        Ok(OPAQUE.into())
    }

    fn static_value(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let kind = self.types.of(expression, &frame.environment)?;
        match &expression.node {
            Node::Variable(_) => Ok(()),
            Node::Property { owner, .. } => self.operands(&[owner], frame).map(drop),
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, &kind, frame).map(drop),
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, &kind, frame).map(drop),
            _ => self.check_dropped(expression, frame),
        }
    }

    fn foreign_child(&mut self, expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let value = match &expression.node {
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, kind, frame)?,
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, kind, frame)?,
            _ => OPAQUE.into(),
        };
        if value == OPAQUE || self.types.returns_unknown_stub(expression, &frame.environment)? {
            return self.call("childStub", vec![], frame, &expression.at);
        }

        Ok(value)
    }

    pub(crate) fn captured_names(&self, function: &Rc<Function>, frame: &Rc<Frame>) -> Result<Vec<String>> {
        match self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, function)) {
            Some(literal) => Ok(literal.captures.clone()),
            None => self.captures(function, Some(frame)),
        }
    }

    pub(crate) fn check_callback(&mut self, parameter: &Parameter, given: &Type, frame: &Rc<Frame>) -> Result<()> {
        let Some(hint) = &parameter.hint else { return Ok(()) };
        let fits = self.fits(hint, given, &frame.environment.scope)?
            || self.assumes_fit(given, hint, &format!("the argument ${} of a promise callback", parameter.name), &parameter.at)?;
        if given.kind == Kind::Object || !fits {
            return unsupported(&parameter.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
        }

        Ok(())
    }

    pub(crate) fn listed_item(&self, name: &str, list: &Type, at: &At) -> Result<(Type, bool)> {
        let element = list.element.as_ref().map_or_else(|| Kind::Promise.into(), |element| (**element).clone());
        let is_mixed = element.kind == Kind::Ambiguous && element.element.is_some();
        let has_values = element.nullable || !is_mixed && !element.is(&[Kind::Promise, Kind::Scope]);
        if list.kind != Kind::Array || list.nullable || has_values && !self.types.gives_promises_or_values(list)? {
            return unsupported(at, format_args!("argument of Promise::{name}()"));
        }

        Ok((element, has_values))
    }

    pub(crate) fn promise_list(&mut self, name: &str, kind: &Type, value: &str, frame: &Rc<Frame>, at: &At) -> Result<(Type, String, String)> {
        let (element, has_values) = self.listed_item(name, kind, at)?;
        if has_values {
            let list = self.slot(frame, "list");
            self.store(&list, value, at)?;
            let promises = self.call("promised", vec![("values", format!("Values({})", self.load(&list)))], frame, at)?;
            return Ok((element, format!("{promises}.promise"), self.load(&list)));
        }
        let index = self.fresh("i");
        let promise = self.promise(format!("{value}[{index}].value"), &element);

        Ok((element, format!("[{index} \\in 1..Len({value}) |-> {promise}]"), value.into()))
    }

    pub(crate) fn add_field(&mut self, name: &'static str, initial: &'static str) {
        self.extras.insert(name, initial);
    }

    fn combinator(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some(argument) = arguments.first().map(|argument| &argument.value) else {
            return unsupported(at, "call without arguments");
        };
        let kind = self.expression_type(argument, &frame.environment)?;
        let values = self.values(arguments, frame)?;
        let value = &values[0];
        if name == "reject" {
            if kind.kind == Kind::Throwable && !kind.nullable {
                failures::thrown(self, argument, value, frame)?;
                return self.call("rejected", vec![("value", value.clone())], frame, at);
            }
            if kind.is_opaque() || !self.types.is_value(&kind)? {
                return unsupported(at, "non-throwable reason in Promise::reject()");
            }
            let class = self.throwable(REJECTED_VALUE)?;
            let error = format!("([value |-> {value}] @@ Throwable({class}, \"\", Null))");
            return self.call("rejected", vec![("value", error)], frame, at);
        }
        if name == "resolve" {
            if self.types.is_unknown(&kind)? {
                return unsupported(at, "value that the model does not know in Promise::resolve()");
            }
            if kind.is(&[Kind::Promise, Kind::Scope]) && !kind.nullable {
                return Ok(value.clone());
            }
            if !self.types.is_value(&kind)? {
                return unsupported(at, format_args!("argument of Promise::{name}()"));
            }
            return self.call("resolved", vec![("value", value.clone())], frame, at);
        }
        let (element, promises, value) = self.promise_list(name, &kind, value, frame, at)?;
        let mut operation = vec![("promises", promises)];
        if name == "some" {
            let Some(count) = arguments.get(1) else { return unsupported(at, "missing count in Promise::some()") };
            if self.expression_type(&count.value, &frame.environment)?.kind != Kind::Int {
                return unsupported(at, "count in Promise::some()");
            }
            operation.push(("count", values[1].clone()));
        }
        if matches!(name, "any" | "some") {
            self.throwable(LENGTH_EXCEPTION)?;
        }
        if matches!(name, "any" | "race") {
            let gives_object = element.element.as_ref().is_some_and(|given| given.kind == Kind::Object);
            operation.push(("links", if gives_object { operation[0].1.clone() } else { tla::sequence([]) }));
        }
        if matches!(name, "all" | "some") {
            operation.push(("keys", format!("Keys({value})")));
        }

        self.call(name, operation, frame, at)
    }

    fn workflow_method(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let first = arguments.first().map(|argument| &argument.value);
        for argument in arguments.iter().filter(|argument| is_options(&argument.value)) {
            self.check_dropped(&argument.value, frame)?;
        }
        match (name, first) {
            ("now", _) => Ok(format!("[time |-> {s}.time, frame |-> Len({s}.commands)]", s = self.state())),
            ("newChildWorkflowStub" | "newUntypedChildWorkflowStub", _) => self.call("childStub", vec![], frame, at),
            ("newUntypedExternalWorkflowStub", Some(execution)) => self.external_target(execution, frame),
            ("newExternalWorkflowStub", Some(_)) => match argument(arguments, 1, "execution") {
                Some(execution) => self.external_target(execution, frame),
                None => unsupported(at, "external workflow stub without an execution"),
            },
            ("executeActivity", _) => {
                let options = self.types.stub_options(argument(arguments, 2, "options"), &frame.environment)?;
                self.execute_activity(arguments, options, kind, frame, at)
            }
            ("executeNexusOperation", _) => {
                let options = self.types.stub_options(argument(arguments, 2, "options"), &frame.environment)?;
                self.execute_nexus(arguments, options, kind, frame, at)
            }
            ("executeChildWorkflow", _) => {
                let options = self.types.stub_options(argument(arguments, 2, "options"), &frame.environment)?;
                let name = self.name_argument(arguments, "type", frame, at)?;
                let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
                self.record_results(&name, kind, at)?;
                self.start_child(&name, vec![("args", payload), ("stub", "0".into()), ("result", "TRUE".into())], options, frame, at)
            }
            ("continueAsNew", _) => {
                let name = self.name_argument(arguments, "type", frame, at)?;
                let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
                self.call("continueAsNew", vec![("name", tla::string(&name)), ("args", payload)], frame, at)
            }
            ("timer", Some(interval)) => {
                let interval = self.interval(interval, frame)?;
                self.call("timer", interval, frame, at)
            }
            ("await", _) => {
                let closures = self.closures(arguments, frame)?;
                self.call("await", vec![("closures", closures)], frame, at)
            }
            ("awaitWithTimeout", Some(interval)) => {
                let mut operation = self.interval(interval, frame)?;
                operation.push(("closures", self.closures(&arguments[1..], frame)?));
                self.call("awaitWithTimeout", operation, frame, at)
            }
            ("getVersion", _) => {
                let id = self.change_id(arguments, frame, at)?;
                let bound = |position, name| {
                    argument(arguments, position, name)
                        .and_then(|value| self.project.evaluate(value, &frame.environment.scope).ok())
                        .filter(Value::is_i64)
                        .ok_or_else(|| Error::at(at, format!("Unsupported {name} of getVersion()")))
                        .and_then(|value| if tla::outside_the_model(&value).is_some() { Err(outside_the_range(at)) } else { Ok(value) })
                };
                let (minimum, maximum) = (bound(1, "minSupported")?, bound(2, "maxSupported")?);
                if minimum.as_i64() > maximum.as_i64() {
                    return Err(Error::refused(
                        at,
                        format!("The minimum version {minimum} of getVersion() is larger than the maximum version {maximum}"),
                        &Action::Do(
                            "The Go SDK of RoadRunner fails each workflow task at this call. Give a minimum version that is not larger than the maximum version",
                        ),
                    ));
                }
                self.versioned = true;
                self.call(name, vec![("change", id), ("minimum", tla::literal(&minimum)), ("maximum", tla::literal(&maximum))], frame, at)
            }
            ("sideEffect", Some(_)) | ("uuid" | "uuid4" | "uuid7", _) => {
                let value = match (name, first) {
                    ("sideEffect", Some(callback)) => self.side_effect(callback, frame)?,
                    _ => OPAQUE.into(),
                };
                self.call("sideEffect", vec![("value", format!("IF Recorded(s) THEN Null ELSE {value}"))], frame, at)
            }
            ("async" | "asyncDetached", Some(callback)) => {
                let callable = self.types.of(callback, &frame.environment)?;
                if callable.kind != Kind::Closure {
                    return unsupported(at, format_args!("coroutine of the type {}", callable.kind));
                }
                let closure = self.expression(callback, frame)?;
                let detached = tla::boolean(name == "asyncDetached").into();
                self.scopes = true;
                self.call("async", vec![("closure", closure), ("detached", detached)], frame, at)
            }
            ("runLocked", _) => self.inline_method(WORKFLOW, &self.project.method_at(at, WORKFLOW, name)?, WORKFLOW_OBJECT.into(), arguments, frame, at),
            ("upsertSearchAttributes", _) => api::info::upsert_search_attributes(self, arguments, frame, at),
            ("upsertTypedSearchAttributes", _) => api::info::upsert_typed_search_attributes(self, arguments, frame, at),
            ("upsertMemo", _) => api::info::upsert_memo(self, arguments, frame, at),
            ("allHandlersFinished", _) => Ok(format!("HandlersFinished({})", self.state())),
            ("isReplaying", _) => Ok(format!("{}.replay", self.state())),
            ("getInstance", _) => Ok(WORKFLOW_OBJECT.into()),
            ("registerSignal", _) => api::register_signal::translate(self, arguments, frame, at),
            ("registerQuery", _) => api::register_query::translate(self, arguments, frame, at),
            ("registerUpdate", _) => api::register_update::translate(self, arguments, frame, at),
            ("registerDynamicSignal", _) => api::register_dynamic_signal::translate(self, arguments, frame, at),
            ("registerDynamicQuery", _) => api::register_dynamic_query::translate(self, arguments, frame, at),
            ("registerDynamicUpdate", _) => api::register_dynamic_update::translate(self, arguments, frame, at),
            ("setCurrentDetails", _) => api::details::set(self, arguments, frame, at),
            ("getCurrentDetails", _) => Ok(api::details::get(self)),
            ("getInput", _) => api::get_input::translate(self, arguments, frame, at),
            ("getUpdateContext", _) => api::get_update_context::translate(self, arguments, frame, at),
            (name, _) if CONTEXT_VALUES.contains(&name) => {
                self.assume_unknown(&format!("the result of Workflow::{name}()"), at);
                Ok(OPAQUE.into())
            }
            _ => self.opaque(&arguments.iter().map(|argument| &argument.value).filter(|value| !is_options(value)).collect::<Vec<_>>(), frame),
        }
    }

    fn interval(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<Vec<(&'static str, String)>> {
        let kind = self.types.of(expression, &frame.environment)?;
        let constant = match &expression.node {
            Node::StaticProperty { class, name } if !kind.is_opaque() => match self.types.static_property(&expression.at, class, name, &frame.environment)? {
                Value::String(text) => constant_interval(&Expr { at: expression.at.clone(), node: Node::String(text) }),
                _ => None,
            },
            _ => constant_interval(expression),
        };
        let (seconds, milliseconds) = match constant {
            Some(total) => match i64::try_from(total / 1000) {
                Ok(seconds) if tla::outside_the_model(&seconds.into()).is_none() => (seconds.to_string(), (total % 1000).to_string()),
                _ => return Err(outside_the_range(&expression.at)),
            },
            None if kind.is_opaque() => {
                let assumption = "the duration is not negative and that the operation raises no PHP error";
                self.assume_safe("the duration of the timer", assumption, "the timer", &expression.at);
                (self.opaque(&[expression], frame)?, OPAQUE.into())
            }
            None if kind.kind == Kind::Int => (self.expression(expression, frame)?, "0".into()),
            None => return unsupported(&expression.at, "interval"),
        };

        Ok(vec![("seconds", seconds), ("milliseconds", milliseconds)])
    }

    fn closures(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let mut last = 0;
        for (position, argument) in arguments.iter().enumerate() {
            if !matches!(argument.value.node, Node::Closure(_)) && self.breaks(&argument.value, frame) {
                last = position;
            }
        }
        let mut saved = vec![];
        let mut closures = vec![];
        for (position, argument) in arguments.iter().enumerate() {
            if position == 0
                && let Node::Closure(function) = &argument.value.node
            {
                self.check_condition_reads(function, frame, &argument.value.at)?;
                self.checked_conditions.push(Rc::as_ptr(function));
            }
            let closure = self.await_condition(&argument.value, frame)?;
            if position < last {
                let place = self.slot(frame, "condition");
                self.store(&place, &closure, &argument.value.at)?;
                saved.push((position, place));
            }
            closures.push(closure);
        }
        for (position, place) in saved {
            closures[position] = self.load(&place);
        }

        Ok(tla::sequence(closures))
    }

    pub(crate) fn await_condition(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(value, &frame.environment)?;
        if kind.is(&[Kind::Promise, Kind::Scope]) && !kind.nullable {
            let promise = self.expression(value, frame)?;
            return Ok(format!("[promise |-> {}]", self.promise(promise, &kind)));
        }
        let Some(class) = kind.class.as_ref().filter(|_| is_mutex(&kind) && kind.kind == Kind::Object && !kind.nullable) else {
            return self.pure_closure(value, frame, false);
        };
        let mutex = self.expression(value, frame)?;
        let is_locked = self.project.method_at(&value.at, class, "isLocked")?;
        let name = unique(&format!("{}_condition", self.label(&frame.environment, &value.at)), |name| self.conditions.contains_key(name));
        let block = self.block.take();
        self.pure = true;
        let locked = self.pure_method(class, &is_locked, "closure.vars.mutex", &[], frame, &value.at);
        self.pure = false;
        self.block = block;
        self.conditions.insert(name.clone(), format!("~{}", locked?));

        Ok(tla::record(&[("pc", tla::string(&name)), ("up", "c".into()), ("vars", tla::fields(&[("mutex", mutex)]))]))
    }

    fn unknown_condition(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Error> {
        Ok(match self.types.opaque_source(expression, environment)? {
            Some((origin, action)) => Error::refused(&expression.at, format!("The condition uses a value that the model does not know from {origin}"), &action),
            None => Error::at(&expression.at, format!("The condition uses the type {}", Kind::Opaque)),
        })
    }

    pub(crate) fn promise_callback(
        &mut self,
        callback: &Expr,
        function: &Rc<Function>,
        element: &Type,
        rejected: bool,
        frame: &Rc<Frame>,
    ) -> Result<(String, bool)> {
        self.writable(&callback.at)?;
        if let Some(parameter) = function.parameters.first().filter(|_| !rejected) {
            self.types.learn_parameter(function, parameter, element.clone())?;
        }
        let assumed = self.assumed();
        if matches!(callback.node, Node::Closure(_))
            && !self.types.returned(&frame.environment.child(function))?.is(&[Kind::Scope, Kind::Promise])
            && let Ok(test) = self.pure_closure(callback, frame, true)
        {
            return Ok((test, false));
        }
        self.forget_assumed(assumed);
        if let Some(parameter) = function.parameters.first().filter(|_| !rejected) {
            self.check_callback(parameter, element, frame)?;
        }
        let routine = match callback.node {
            Node::Closure(_) => self.closure(function, frame, &callback.at)?,
            _ => self.expression(callback, frame)?,
        };
        let captured = self.captured_names(function, frame)?;
        let into = function.parameters.first().map_or_else(String::new, |parameter| into(parameter, &captured));

        Ok((format!("([into |-> {}] @@ {routine})", tla::string(&into)), true))
    }

    fn pure_closure(&mut self, expression: &Expr, frame: &Rc<Frame>, callback: bool) -> Result<String> {
        let at = &expression.at;
        let Node::Closure(function) = &expression.node else {
            return Err(Error::at(at, "The condition must be a closure literal"));
        };
        self.writable(at)?;
        let environment = frame.environment.child(function);
        let label = format!("{}_condition", self.label(&environment, at));
        let name = unique(&label, |name| self.conditions.contains_key(name));

        let condition = Frame::new(environment, frame.routine, Link::Condition, Some(frame.clone()));
        let mut captured = vec![];
        for variable in self.captures(function, Some(frame))? {
            let value = self.captured(&variable, function, frame, at)?;
            captured.push((variable, value));
        }

        if callback && let Some(parameter) = function.parameters.first() {
            let gives_object = self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object;
            let argument = if gives_object { "Created(closure.argument)" } else { "closure.argument" };
            condition.bindings.borrow_mut().insert(parameter.name.clone(), argument.into());
        }
        let block = self.block.take();
        let given: Vec<_> = captured.iter().map(|(name, _)| (name.clone(), format!("closure.vars.{}", tla::identifier(name)))).collect();
        self.bind_values(&condition, &given);
        self.pure = true;
        let outer = (self.guesses.replace(vec![]), std::mem::replace(&mut self.decides, !callback));
        let unproven = self.unproven.len();
        let calls = self.calls.len();
        let outer_condition = self.types.in_condition.replace(!callback);
        let test = self.pure_body(&function.body, &[], &Rc::new(condition));
        let guesses = std::mem::replace(&mut self.guesses, outer.0).unwrap_or_default();
        self.decides = outer.1;
        self.types.in_condition.set(outer_condition);
        self.pure = false;
        self.block = block;
        for (place, _) in &mut self.unproven[unproven..] {
            place.clone_from(&self.block);
        }
        self.conditions.insert(name.clone(), agreed("Decided", test?, guesses.len(), "closure.given"));
        let mut closure = vec![("pc", tla::string(&name)), ("up", "c".into()), ("vars", tla::fields(&captured))];
        closure.extend(failures::reads(self, &name));
        if !guesses.is_empty() {
            self.chooses = true;
            closure.push(("guesses", tla::sequence(guesses.into_iter().map(|guess| guess.text))));
            closure.push(("first", tla::boolean(false).into()));
        }
        if self.calls.len() > calls {
            closure.push(("forgets", FORGOTTEN_BY_CONDITIONS.into()));
        }

        Ok(tla::record(&closure))
    }

    fn side_effect(&mut self, callback: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let Some(closure) = self.types.of(callback, &frame.environment)?.closure().cloned() else {
            return Err(Error::at(&callback.at, "The side effect must be a closure"));
        };
        if self.types.returned(&closure)?.is_opaque() {
            self.check_effect_changes(&closure, frame)?;
            return Ok(OPAQUE.into());
        }

        Ok(format!("Decoded({})", self.call_closure(&closure, callback, &[], frame)?))
    }

    fn check_effect_changes(&mut self, closure: &Rc<Environment>, frame: &Rc<Frame>) -> Result<()> {
        let shared: Vec<&str> = closure.function.uses.iter().filter(|item| item.by_reference).map(|item| item.name.as_str()).collect();
        let is_local = |target: &Expr| target_variable(target).is_some_and(|name| name != "this" && !shared.contains(&name));
        let called = Rc::new(Frame::new(closure.clone(), frame.routine, Link::Inline, Some(frame.clone())));
        let mut parts = vec![];
        for statement in &closure.function.body {
            statement.walk(&mut |statement| {
                for expression in statement.expressions() {
                    expression.walk(&mut |part| parts.push(part));
                }
            });
        }
        for part in parts {
            let is_change = match &part.node {
                Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => !is_local(target),
                Node::Function { arguments, .. } if is_write(&part.node) => !arguments.first().is_some_and(|argument| is_local(&argument.value)),
                Node::Method { owner, .. } => self.types.of(owner, &closure.clone())?.kind == Kind::Object && self.changes(part, &called),
                Node::StaticMethod { class, .. } => is_relative(class) && self.changes(part, &called),
                Node::Invoke { .. } | Node::Yield(_) | Node::YieldFrom(_) => self.changes(part, &called),
                _ => false,
            };
            if is_change {
                return unsupported(&part.at, "change in a side effect with a value that the model does not know");
            }
        }

        Ok(())
    }

    fn call_closure(&mut self, environment: &Rc<Environment>, callee: &Expr, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let at = &callee.at;
        if !environment.parent.as_ref().is_some_and(|parent| Rc::ptr_eq(parent, &frame.environment)) {
            return unsupported(at, "call of a closure from another function");
        }
        let function = environment.function.clone();
        for (parameter, given) in function.parameters.iter().zip(bind(&function.parameters, arguments).unwrap_or_default()) {
            if let Some(value) = given.map(|index| &arguments[index].value) {
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.given(value, &frame.environment)?, &value.at)?;
            }
        }
        let is_new = matches!(callee.node, Node::Closure(_));
        let closure = if is_new { String::new() } else { self.expression(callee, frame)? };
        let is_split = self.splits(arguments, frame);
        let mut captured = vec![];
        for name in self.captures(&function, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = if is_new { self.captured(&name, &function, frame, at)? } else { format!("{closure}.vars.{}", tla::identifier(&name)) };
            captured.push((name, self.hold(value, is_split, frame, at)?));
        }
        let Some(mut values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        values.extend(captured.iter().map(|(name, value)| (name.clone(), self.held(value))));
        let pure = self.attempt(frame, &mut |compiler| {
            let called = Frame::new(environment.clone(), frame.routine, Link::Inline, Some(frame.clone()));
            compiler.bind_values(&called, &values);
            compiler.pure_body(&function.body, &[], &Rc::new(called))
        });

        match pure {
            Some(value) => Ok(value),
            None => self.inline(environment.clone(), &values, None, frame, at, Link::Inline),
        }
    }

    fn splits(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> bool {
        !self.pure && arguments.iter().any(|argument| self.changes(&argument.value, frame))
    }

    fn hold(&mut self, value: String, is_split: bool, frame: &Rc<Frame>, at: &At) -> Result<Field> {
        if !is_split {
            return Ok(Field::Literal(value));
        }
        let place = self.slot(frame, "held");
        self.store(&place, &value, at)?;

        Ok(Field::Held(place))
    }

    fn held(&self, field: &Field) -> String {
        match field {
            Field::Literal(value) => value.clone(),
            Field::Held(place) => self.load(place),
        }
    }

    fn invoke(&mut self, callee: &Expr, arguments: &[Argument], is_yielded: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.types.of(callee, &frame.environment)?;
        if let (Kind::Object, Some(class)) = (kind.kind, &kind.class) {
            let owner = self.object(callee, frame)?;
            return self.user_method(class, "__invoke", owner, arguments, frame, at);
        }
        if kind.closures.is_empty() {
            return Err(Error::at(at, "The called closure is not known"));
        }
        let is_local = kind.closure().is_some_and(|closure| closure.parent.as_ref().is_some_and(|parent| Rc::ptr_eq(parent, &frame.environment)));
        let is_generator = kind.closures[0].function.is_generator();
        if is_local && !is_generator {
            return self.call_closure(&kind.closures[0], callee, arguments, frame);
        }
        if is_generator && !arguments.is_empty() {
            return unsupported(at, "arguments of a generator closure");
        }
        if is_generator && !is_local && !is_yielded {
            return unsupported(at, "call of a generator closure from another function that does not yield the call");
        }
        if is_generator {
            return self.expression(callee, frame);
        }
        let closure = self.expression(callee, frame)?;
        let is_split = !self.pure && kind.closures.len() > 1 || self.splits(arguments, frame);
        let closure = self.hold(closure, is_split, frame, at)?;
        self.dispatch(&kind.closures, &closure, arguments, frame, at)
    }

    fn dispatch(&mut self, closures: &[Rc<Environment>], closure: &Field, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some((first, rest)) = closures.split_first() else {
            return Ok(NULL.into());
        };
        if rest.is_empty() {
            return self.call_literal(first, closure, arguments, frame, at);
        }
        let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &first.function)) else {
            return unsupported(&first.function.at, "call of a closure before the code that creates it");
        };
        let entries: Vec<String> = literal.entries.iter().map(|entry| tla::string(entry)).collect();
        let test = format!("{}.pc \\in {{{}}}", self.held(closure), entries.join(", "));

        self.choose(
            &test,
            &mut |compiler| compiler.call_literal(first, closure, arguments, frame, at),
            &mut |compiler| compiler.dispatch(rest, closure, arguments, frame, at),
            frame,
            at,
        )
    }

    fn call_literal(&mut self, environment: &Rc<Environment>, closure: &Field, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let function = environment.function.clone();
        if refuses_count(&function, arguments.len()) {
            return unsupported(at, format_args!("number of arguments of the reference to {}()", function.name));
        }
        let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &function)) else {
            return unsupported(&function.at, "call of a closure before the code that creates it");
        };
        let captures = literal.captures.clone();
        for (parameter, given) in function.parameters.iter().zip(bind(&function.parameters, arguments).unwrap_or_default()) {
            if let Some(value) = given.map(|index| &arguments[index].value) {
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.given(value, &frame.environment)?, &value.at)?;
            }
        }
        let Some(mut values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        let closure = self.held(closure);
        for name in &captures {
            values.push((name.clone(), format!("{closure}.vars.{}", tla::identifier(name))));
        }
        if !captures.iter().any(|name| name == "this") {
            values.push(("this".into(), WORKFLOW_OBJECT.into()));
        }
        let pure = self.attempt(frame, &mut |compiler| {
            let called = Frame::new(environment.clone(), frame.routine, Link::Inline, Some(frame.clone()));
            compiler.bind_values(&called, &values);
            compiler.pure_body(&function.body, &[], &Rc::new(called))
        });

        match pure {
            Some(value) => Ok(value),
            None => self.inline(environment.clone(), &values, None, frame, at, Link::Inline),
        }
    }

    fn accepts_unknown(&mut self, passed: &Type, name: &str, at: &At) -> Result<bool> {
        let is_data = passed.kind == Kind::Opaque && !self.types.is_unknown(passed)?;
        if is_data {
            self.assume_accepted(name, at);
        }

        Ok(is_data)
    }

    fn assume_accepted(&mut self, name: &str, at: &At) {
        self.assume_safe(&format!("the value of the argument of {name}()"), &format!("{name}() accepts the value"), &format!("the call of {name}()"), at);
    }

    fn takes_unknown_text(&mut self, operand: &Expr, frame: &Rc<Frame>) -> Result<bool> {
        let kind = self.types.of(operand, &frame.environment)?;
        let Some(class) = kind.class.as_ref().filter(|_| kind.is(&[Kind::Object, Kind::Opaque])) else {
            return Ok(false);
        };
        if self.types.is_passive_in(std::slice::from_ref(class), "__toString")? {
            self.assume_unknown(&format!("the text of the {class} object"), &operand.at);
            return Ok(true);
        }

        match self.project.is_own(class) {
            true => unsupported(&operand.at, format_args!("conversion of the type {} to a string", kind.kind)),
            false => Ok(false),
        }
    }

    fn assumes_fit(&mut self, passed: &Type, hint: &Hint, value: &str, at: &At) -> Result<bool> {
        let accepts_null = !passed.nullable || self.accepts(hint, &Kind::Null.into(), "")? == Some(true);
        let Some(name) = hint_name(hint).filter(|_| passed.kind == Kind::Opaque && accepts_null && !contradicts(passed, hint)) else {
            return Ok(false);
        };
        let and_call = if value.contains(PRELUDE) { " and that the call raises no PHP error" } else { "" };
        let place = place(self.shown(at));
        self.assume_no_error(
            format!("The tool does not know the value of {value} in {place}. It assumes that the value fits the type {name}{and_call}."),
            format!("the value of {value} in {place} fits the type {name}{and_call}"),
        );

        Ok(true)
    }

    pub fn assume_unknown(&mut self, value: &str, at: &At) {
        self.assume(format!("The tool does not know {value} in {}. It takes the result as a value that the model does not know.", place(at)));
    }

    fn assume_numbers(&mut self, symbol: &str, operands: &[&Expr], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if !self.has_unknown(operands.iter().copied(), frame)? {
            return Ok(());
        }
        for operand in operands {
            if !self.types.of(operand, &frame.environment)?.is_number() {
                let operator = format!("the operator {symbol}");
                self.assume_safe(&format!("the operands of {operator}"), "the operation raises no PHP error", &operator, at);
            }
        }

        Ok(())
    }

    fn assume_library_call(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if self.has_unknown(arguments.iter().map(|argument| &argument.value), frame)? {
            self.assume_call(&format!("the operands of the call {name}()"), name, at);
        }

        Ok(())
    }

    fn assume_first_run(&mut self, call: &Expr) {
        if self.log_guards.contains(&std::ptr::from_ref(call)) {
            return;
        }
        let at = &call.at;
        self.assume(format!(
            "The model takes Workflow::isReplaying() in {} as false. The check does not see a replay. A branch on this value can break a replay.",
            place(at)
        ));
        let reason = "Unsupported Workflow::isReplaying() that is not only for the logger, in a comparison with a replay";
        self.replay_errors.push(Error::refused(at, reason, &CANNOT_CHECK));
    }

    fn assume(&mut self, assumption: String) {
        if !self.assumptions.contains(&assumption) {
            self.assumptions.push(assumption);
        }
    }

    fn assume_call(&mut self, unknown: &str, name: &str, at: &At) {
        self.assume_safe(unknown, "the call raises no PHP error", &format!("the call of {name}()"), at);
    }

    fn assume_safe(&mut self, unknown: &str, assumption: &str, code: &str, at: &At) {
        let place = place(self.shown(at));
        self.assume_no_error(
            format!("The tool does not know {unknown} in {place}. It assumes that {assumption}."),
            format!("{code} in {place} raises no PHP error"),
        );
    }

    fn assume_no_error(&mut self, assumption: String, claim: String) {
        self.assume(assumption);
        let unproven = (self.block.clone(), claim);
        if !self.unproven.contains(&unproven) {
            self.unproven.push(unproven);
        }
    }

    fn function(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.types.chunks(name, arguments, &frame.environment)? {
            return self.user_method(PRELUDE, name, NULL.into(), arguments, frame, at);
        }
        if let (Some(read), [array]) = (self.types.key_read(name, arguments, &frame.environment)?, arguments) {
            return Ok(format!("{}({})", read.operator, self.expression(&array.value, frame)?));
        }
        if !is_built_in_function(name) {
            let place = place(self.shown(at));
            self.assume_no_error(
                format!(
                    "The function {name}() in {place} has no source in the project. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error."
                ),
                format!("the call of {name}() in {place} raises no PHP error"),
            );
            return self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if !is_described_function(name) {
            match arguments {
                [] => self.assume_unknown(&format!("the result of {name}()"), at),
                _ => self.assume_call(&format!("the function {name}()"), name, at),
            }
            self.note_call(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
        }
        if arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            self.assume_array(arguments, frame)?;
            let operands: Vec<&Expr> = arguments
                .iter()
                .map(|argument| match &argument.value.node {
                    Node::Unpack(value) => &**value,
                    _ => &argument.value,
                })
                .collect();
            return self.passed_to_unknown_code(&operands, frame);
        }
        if let ("count", [counted]) = (name, arguments)
            && self.types.has_unknown_count(&self.types.of(&counted.value, &frame.environment)?)?
        {
            self.assume_accepted(name, at);
            return self.opaque(&[&counted.value], frame);
        }
        let is_integer =
            |number: &Type| !number.nullable && (number.kind == Kind::Int || number.kind == Kind::Opaque && number.class.as_deref() == Some("int"));
        let integers = match name {
            "abs" => 1,
            "min" | "max" | "intdiv" => 2,
            _ => 0,
        };
        let is_known = arguments.iter().map(|argument| self.types.of(&argument.value, &frame.environment)).all(|kind| kind.is_ok_and(|kind| !kind.is_opaque()));
        for argument in arguments.iter().take(integers) {
            let number = self.types.of(&argument.value, &frame.environment)?;
            if matches!(name, "min" | "max") && number.is_plain() && kind.is_opaque() {
                if is_known {
                    self.assume_unknown(&format!("the value that {name}() gives"), at);
                }
                continue;
            }
            if !is_integer(&number) && !self.accepts_unknown(&number, name, &argument.value.at)? {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an integer"));
            }
        }
        let accepts_any = |position: usize| {
            matches!((name, position), ("is_null" | "is_array" | "is_string" | "is_int" | "is_bool" | "in_array", 0) | ("array_fill_keys", 1))
        };
        for (_, argument) in arguments.iter().enumerate().filter(|(position, _)| is_described_function(name) && !accepts_any(*position)) {
            let value = self.types.of(&argument.value, &frame.environment)?;
            if value.kind == Kind::Opaque
                && matches!(value.class.as_deref(), None | Some("mixed" | NUMBER))
                && !self.accepts_unknown(&value, name, &argument.value.at)?
            {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that the model does not know"));
            }
        }
        if TEXT_FUNCTIONS.contains(&name) {
            for argument in arguments {
                self.takes_unknown_text(&argument.value, frame)?;
            }
        }
        let array_argument = match name {
            "count" | "array_sum" | "array_shift" | "array_pop" | "array_values" | "array_keys" | "array_slice" | "array_fill_keys" | "array_unique" => {
                arguments.first()
            }
            "in_array" | "array_key_exists" => arguments.get(1),
            _ => None,
        };
        if let Some(argument) = array_argument {
            let array = self.types.of(&argument.value, &frame.environment)?;
            let fits = match array.kind {
                Kind::Throwable => name == "count",
                Kind::Array | Kind::Never => true,
                Kind::Opaque => kind.kind == Kind::Opaque && (!matches!(name, "array_shift" | "array_pop") || can_be_array(&array)),
                _ => false,
            };
            if !fits || array.nullable {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an array"));
            }
            if name == "array_sum" && !sums_integers(&array) {
                self.assume_unknown("the sum of values that can be other than integers", at);
            }
            if name == "array_unique" && kind.kind == Kind::Opaque {
                self.assume_unknown("the distinct values of the array", at);
            }
        }
        match name {
            _ if kind.kind == Kind::Null => {
                self.values(arguments, frame)?;
                return Ok(NULL.into());
            }
            "random_int" => return unsupported(at, "random_int() outside a side effect"),
            "is_null" if kind.is_opaque() => return Ok(format!("KnownIdentical({}, Null)", self.values(arguments, frame)?[0])),
            "array_shift" | "array_pop" => {
                let Some(array) = arguments.first() else { return unsupported(at, format_args!("arguments of {name}()")) };
                return self.take(&array.value, name == "array_shift", frame);
            }
            _ => {}
        }
        if let Some(argument) = arguments.iter().find(|argument| argument.name.is_some()) {
            return unsupported(&argument.value.at, "named argument of a call");
        }
        for (index, argument) in arguments.iter().enumerate() {
            if let Node::Variable(variable) = &argument.value.node
                && let Some(later) = arguments[index + 1..].iter().find(|later| writes(&later.value, variable))
            {
                return unsupported(&later.value.at, format_args!("change of ${variable} in a later argument of {name}()"));
            }
        }
        if name == "array_merge" {
            for argument in arguments {
                let merged = self.types.of(&argument.value, &frame.environment)?;
                if merged.nullable || !(merged.is(&[Kind::Array, Kind::Never]) || merged.kind == Kind::Opaque && merged.class.as_deref() == Some("array")) {
                    return unsupported(&argument.value.at, "value that is not an array in array_merge() or in array unpacking");
                }
            }
        }
        let values = self.values(arguments, frame)?;
        if let ("intdiv", [dividend, divisor]) = (name, &values[..]) {
            if kind.is_opaque() {
                let constant = self.project.evaluate(&arguments[1].value, &frame.environment.scope).ok().and_then(|value| value.as_i64());
                return match constant {
                    Some(0) | None => unsupported(at, "divisor of intdiv() that the model does not know"),
                    Some(_) => Ok(OPAQUE.into()),
                };
            }
            return self.intdiv(dividend, divisor, frame, at);
        }
        let format = if name == "sprintf" { self.types.format(arguments, &frame.environment) } else { None };
        if name == "sprintf" && format.is_none() {
            self.assume_safe("the text of sprintf()", "the arguments fit the format", "the call of sprintf()", at);
        }
        if let Some(pieces) = &format
            && let positions = pieces.iter().filter_map(|piece| if let Piece::Value { position, .. } = piece { Some(position + 2) } else { None })
            && let required = positions.max().unwrap_or(1)
            && required > arguments.len()
        {
            let message = format!("{required} arguments are required, {} given", arguments.len());
            return self.raise("ArgumentCountError", tla::string(&message), frame, at);
        }
        if kind.is_opaque() && kind.kind != Kind::Array {
            return Ok(OPAQUE.into());
        }
        let is_strict = matches!(arguments.get(2).map(|argument| &argument.value.node), Some(Node::Bool(true)));
        let texts = match name {
            "trim" | "strtolower" | "strtoupper" | "strlen" | "mb_strlen" | "implode" => 1,
            "str_contains" | "str_starts_with" => 2,
            _ => 0,
        };
        for argument in arguments.iter().take(texts) {
            let text = self.types.of(&argument.value, &frame.environment)?;
            if text.kind != Kind::String || text.nullable {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not a string"));
            }
        }

        Ok(match (name, &values[..]) {
            ("count", [error]) if self.expression_type(&arguments[0].value, &frame.environment)?.kind == Kind::Throwable => format!("{error}.count"),
            ("count", [array]) => format!("Len({array})"),
            ("array_sum", [array]) => format!("Sum({array}, {})", range_message(at)),
            ("abs", [value]) => format!("(IF {value} < 0 THEN -{value} ELSE {value})"),
            ("min", [first, second]) => format!("Min({first}, {second})"),
            ("max", [first, second]) => format!("Max({first}, {second})"),
            ("in_array", [needle, array, _]) if is_strict => {
                let element = self.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
                let index = self.fresh("index");
                let test = equal(&format!("{array}[{index}].value"), &element, needle, &self.types.of(&arguments[0].value, &frame.environment)?, at)?;
                format!("(\\E {index} \\in 1..Len({array}) : {test})")
            }
            ("in_array", [needle, array]) => {
                let element = self.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
                let is_comparable =
                    |kind: &Type| kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Never]) || kind.kind == Kind::Mixed && kind.class.is_none();
                if !is_comparable(&element) || !is_comparable(&self.types.of(&arguments[0].value, &frame.environment)?) {
                    return unsupported(at, "comparison of in_array() without the argument true");
                }
                let index = self.fresh("index");
                format!("(\\E {index} \\in 1..Len({array}) : LooselySame({array}[{index}].value, {needle}))")
            }
            ("array_key_exists", [key, array]) => format!("HasKey({array}, {})", self.key(&arguments[0].value, key, frame)?),
            ("is_null", [value]) => format!("({value} = Null)"),
            ("implode", [glue, array]) => {
                let element = self.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
                if !element.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Mixed]) {
                    return unsupported(&arguments[1].value.at, format_args!("element of the type {} in implode()", element.kind));
                }
                format!("Implode({glue}, Values({array}))")
            }
            ("sprintf", _) => return self.sprintf(&format.unwrap_or_default(), arguments, &values, frame),
            ("array_values", [array]) => format!("ArrayValues({array})"),
            ("array_keys", [array]) => format!("ArrayKeys({array})"),
            ("array_unique", [array]) => format!("Unique({array})"),
            ("array_slice", [array, offset]) => format!("Slice({array}, {offset}, Len({array}))"),
            ("array_slice", [array, offset, length]) => format!("Slice({array}, {offset}, {length})"),
            ("range", [from, to]) => {
                for argument in arguments {
                    let bound = self.types.of(&argument.value, &frame.environment)?;
                    if bound.kind != Kind::Int || bound.nullable {
                        return unsupported(&argument.value.at, "argument of range() that is not an integer");
                    }
                }
                format!("RangeArray({from}, {to})")
            }
            ("array_fill_keys", [keys, value]) => format!("FillKeys({keys}, {value})"),
            ("trim", [text]) => format!("Trim({text})"),
            ("strtolower", [text]) => format!("ToLower({text})"),
            ("strtoupper", [text]) => format!("ToUpper({text})"),
            ("strlen" | "mb_strlen", [text]) => format!("ByteLength({text})"),
            ("str_contains", [text, part]) => format!("Contains({text}, {part})"),
            ("str_starts_with", [text, part]) => format!("StartsWith({text}, {part})"),
            ("array_merge", [first, rest @ ..]) => rest.iter().fold(format!("Renumbered({first})"), |merged, array| format!("Merged({merged}, {array})")),
            ("is_array" | "is_string" | "is_int" | "is_bool", [value]) => match type_test(name, &self.types.of(&arguments[0].value, &frame.environment)?) {
                TypeTest::Known(answer) => tla::boolean(answer).into(),
                TypeTest::UnlessNull => format!("({value} /= Null)"),
                TypeTest::Integer => format!("({value} \\in Int)"),
                TypeTest::Shown => format!("HasType({value}, {})", tla::string(name)),
                TypeTest::Unknown => OPAQUE.into(),
            },
            _ => return unsupported(at, format_args!("arguments of {name}()")),
        })
    }

    fn intdiv(&mut self, dividend: &str, divisor: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.pure {
            return unsupported(at, "intdiv() in a condition");
        }
        let (stored_dividend, stored_divisor) = (self.slot(frame, "dividend"), self.slot(frame, "divisor"));
        self.store(&stored_dividend, dividend, at)?;
        self.store(&stored_divisor, divisor, at)?;
        let (failed, divided) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{} = 0", self.load(&stored_divisor)), &failed, &divided, &failed, at)?;
        self.raise("DivisionByZeroError", tla::string("Division by zero"), frame, at)?;
        self.jump(&divided, &divided, at)?;
        let (dividend, divisor) = (self.load(&stored_dividend), self.load(&stored_divisor));
        let absolute = |value: &str| format!("(IF {value} < 0 THEN -{value} ELSE {value})");
        let quotient = format!("({} \\div {})", absolute(&dividend), absolute(&divisor));

        Ok(format!("(IF ({dividend} < 0) = ({divisor} < 0) THEN {quotient} ELSE -{quotient})"))
    }

    fn library(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let (Some(operator), [array]) = (key_order::operator(name), arguments)
            && key_order::is_exact(name, arguments, &self.types.of(&array.value, &frame.environment)?)
        {
            return Ok(format!("{operator}({})", self.expression(&array.value, frame)?));
        }
        if let Some(unknown) = self.types.unknown_array(name, arguments, &frame.environment)? {
            let place = place(at);
            self.assume_no_error(
                format!("The tool does not know the value that {name}() gives in {place}. It takes the result as a value that the model does not know and assumes that the call raises no PHP error."),
                format!("the call of {name}() in {place} raises no PHP error"),
            );
            let read = if matches!(name, "usort" | "uasort" | "uksort") { 1 } else { arguments.len() };
            let values: Vec<_> = arguments.iter().take(read).map(|argument| &argument.value).collect();
            if unknown.kind != Kind::Array {
                return self.opaque(&values, frame);
            }
            let values = self.operands(&values, frame)?;
            return Ok(format!("[position \\in DOMAIN {} |-> {}]", values[0], tla::entry("position - 1", OPAQUE)));
        }
        if let ("array_filter_true", [array]) = (name, arguments)
            && let Node::Closure(same) = prelude::arrow(at, 1, |arguments| arguments[0].value.node.clone())
            && let Some(value) = self.each("array_filter", &array.value, &same, frame, at)?
        {
            return Ok(value);
        }
        let each = match (name, arguments) {
            ("array_map", [callback, array]) if self.pure => Some((callback, array)),
            ("array_filter", [array, callback]) => Some((callback, array)),
            _ => None,
        };
        if let Some((Argument { value: Expr { node: Node::Closure(callback), .. }, .. }, array)) = each
            && let Some(value) = self.each(name, &array.value, callback, frame, at)?
        {
            return Ok(value);
        }
        if self.pure && each.is_some() {
            return unsupported(at, format_args!("callback of {name}()"));
        }

        self.user_method(PRELUDE, name, NULL.into(), arguments, frame, at)
    }

    fn each(&mut self, name: &str, array: &Expr, callback: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
        let kind = self.types.of(array, &frame.environment)?;
        if callback.shape != Shape::Arrow || callback.parameters.len() != 1 || kind.kind != Kind::Array || kind.nullable {
            return Ok(None);
        }
        let entry = self.fresh("entry");
        let environment = item_callback(callback, kind.element_or_mixed(), &frame.environment);
        let called = self.called(environment.clone(), &format!("{entry}.value"), frame, at)?;
        let guesses = self.guesses.take();
        let value = self.attempt(frame, &mut |compiler| compiler.item(name, &called));
        if value.is_none() && self.pure {
            self.guesses = Some(vec![]);
            self.has_unknown_items |= self.attempt(frame, &mut |compiler| compiler.item(name, &called)).is_some();
        }
        self.guesses = guesses;
        let Some(mut value) = value else { return Ok(None) };
        let block = self.block.clone();
        let array = self.expression(array, frame)?;
        if self.block != block {
            let called = self.called(environment, &format!("{entry}.value"), frame, at)?;
            value = self.item(name, &called)?;
        }
        if name == "array_filter" {
            return Ok(Some(format!("SelectSeq({array}, LAMBDA {entry} : {value})")));
        }
        let items = self.fresh("items");

        Ok(Some(format!(
            "(LET {items} == {array} IN [position \\in DOMAIN {items} |-> LET {entry} == {items}[position] IN [{entry} EXCEPT !.value = {value}]])"
        )))
    }

    fn called(&mut self, environment: Rc<Environment>, argument: &str, frame: &Rc<Frame>, at: &At) -> Result<Rc<Frame>> {
        let callback = environment.function.clone();
        let called = Frame::new(environment, frame.routine, Link::Inline, Some(frame.clone()));
        for name in self.captures(&callback, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = self.read(&name, frame, at)?;
            called.bindings.borrow_mut().insert(name, value);
        }
        called.bindings.borrow_mut().extend(callback.parameters.iter().map(|parameter| (parameter.name.clone(), argument.to_string())));

        Ok(Rc::new(called))
    }

    fn item(&mut self, name: &str, called: &Rc<Frame>) -> Result<String> {
        let function = called.environment.function.clone();
        let Some(StatementKind::Return(Some(body))) = function.body.first().map(|statement| &statement.kind) else {
            return unsupported(&function.at, format_args!("callback of {name}()"));
        };

        if name == "array_map" { self.pure_return(Some(body), called, &body.at) } else { self.truth(body, called) }
    }

    fn take(&mut self, array: &Expr, is_first: bool, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(array, &frame.environment)?;
        let value = self.expression(array, frame)?;
        if kind.kind == Kind::Opaque {
            self.assign(array, OPAQUE.into(), &kind, frame)?;
            return Ok(OPAQUE.into());
        }
        let (taken, rest) = if is_first {
            (format!("Head({value}).value"), format!("Renumbered(Tail({value}))"))
        } else {
            (format!("{value}[Len({value})].value"), format!("Popped({value})"))
        };
        self.assign(array, format!("(IF {value} = <<>> THEN <<>> ELSE {rest})"), &kind, frame)?;

        Ok(format!("(IF {value} = <<>> THEN Null ELSE {taken})"))
    }

    fn sprintf(&mut self, pieces: &[Piece], arguments: &[Argument], values: &[String], frame: &Rc<Frame>) -> Result<String> {
        let mut parts = vec![];
        for piece in pieces {
            let (position, conversion, width, fill, is_left) = match piece {
                Piece::Text(text) if text.is_empty() => continue,
                Piece::Text(text) => {
                    parts.push(tla::string(text));
                    continue;
                }
                Piece::Value { position, conversion, width, fill, is_left } => (position + 1, *conversion, *width, *fill, *is_left),
                Piece::Unknown => return Ok(OPAQUE.into()),
            };
            let (argument, value) = (&arguments[position].value, &values[position]);
            let kind = self.types.of(argument, &frame.environment)?;
            let converted = match kind.kind {
                _ if conversion == 's' => text(value.clone(), &kind, &argument.at)?,
                _ if kind.is_opaque() => OPAQUE.into(),
                Kind::Int if kind.nullable => format!("(IF {value} = Null THEN \"0\" ELSE ToString({value}))"),
                Kind::Int => format!("ToString({value})"),
                Kind::Null => tla::string("0"),
                other => return unsupported(&argument.at, format_args!("conversion of the type {other} to an integer")),
            };
            parts.push(match width {
                _ if converted == OPAQUE => converted,
                0 => converted,
                _ if conversion == 'd' && fill == '0' => format!("ZeroPadded({converted}, {width})"),
                _ => format!("Filled({converted}, {width}, {}, {})", tla::string(&fill.to_string()), tla::boolean(is_left)),
            });
        }

        Ok(concatenate(&parts))
    }
}

fn unique(label: &str, is_used: impl Fn(&str) -> bool) -> String {
    let mut name = label.to_string();
    let mut number = 2;
    while is_used(&name) {
        name = format!("{label}_{number}");
        number += 1;
    }

    name
}

fn concatenate(parts: &[String]) -> String {
    match parts {
        [] => tla::string(""),
        _ if parts.iter().any(|part| part == OPAQUE) => OPAQUE.into(),
        [part] => part.clone(),
        _ => format!("({})", parts.join(" \\o ")),
    }
}

fn text(value: String, kind: &Type, at: &At) -> Result<String> {
    Ok(match kind.kind {
        _ if kind.is_opaque() => OPAQUE.into(),
        Kind::String if kind.nullable => format!("(IF {value} = Null THEN \"\" ELSE {value})"),
        Kind::String => value,
        Kind::Int if !kind.nullable => format!("ToString({value})"),
        Kind::Bool => format!("(IF {value} = TRUE THEN \"1\" ELSE \"\")"),
        Kind::Null => tla::string(""),
        Kind::Mixed | Kind::Never => format!("Text({value})"),
        other => return unsupported(at, format_args!("conversion of the type {other} to a string")),
    })
}

fn is_only_filled(array: &Expr, function: &Function) -> bool {
    let Node::Variable(name) = &array.node else { return false };
    let is_assigned = |node: &Node| matches!(node, Node::Assign(target, _) if matches!(&target.node, Node::Variable(other) if other == name));

    !function.body.iter().any(|statement| statement.any(&mut |node| is_assigned(node)))
}

fn holds_object(kind: &Type) -> bool {
    kind.kind == Kind::Array && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object || holds_object(element))
}

fn call_parts<'e>(owner: &'e Expr, arguments: &'e [Argument]) -> Vec<&'e Expr> {
    std::iter::once(owner).chain(arguments.iter().map(|argument| &argument.value)).collect()
}

pub(crate) fn into(parameter: &Parameter, captured: &[String]) -> String {
    if captured.contains(&parameter.name) { format!("{}_2", parameter.name) } else { parameter.name.clone() }
}

fn caught_class(parameter: &Parameter) -> Option<&str> {
    match &parameter.hint {
        Some(Hint::Name(name)) if name != "Throwable" && !parameter.by_reference && !parameter.variadic => Some(name),
        _ => None,
    }
}

fn takes_each_error(parameter: &Parameter) -> bool {
    parameter.hint.as_ref().is_none_or(|hint| matches!(hint, Hint::Name(name) if name == "Throwable"))
}

fn is_options(expression: &Expr) -> bool {
    match &expression.node {
        Node::Method { owner, .. } => is_options(owner),
        Node::New { class, .. } | Node::StaticMethod { class, .. } => class.ends_with("Options"),
        _ => false,
    }
}

pub(crate) fn base(expression: &Expr) -> &Expr {
    match &expression.node {
        Node::Index { array, .. } => base(array),
        _ => expression,
    }
}

fn handle_class(kind: &Type) -> Option<&'static str> {
    match (kind.kind, &kind.class) {
        (Kind::Activity, Some(_)) => Some(ACTIVITY_PROXY),
        (Kind::Activity, None) => Some(UNTYPED_ACTIVITY),
        (Kind::Child, Some(_)) => Some(CHILD_PROXY),
        (Kind::Child, None) => Some(UNTYPED_CHILD),
        (Kind::External, Some(_)) => Some(EXTERNAL_PROXY),
        (Kind::External, None) => Some(UNTYPED_EXTERNAL),
        (Kind::Nexus, Some(_)) => Some(NEXUS_PROXY),
        (Kind::Nexus, None) => Some(UNTYPED_NEXUS),
        (Kind::NexusHandle, _) => Some(NEXUS_HANDLE),
        _ => None,
    }
}

fn given_name(kind: &Type) -> Option<&'static str> {
    match kind.kind {
        Kind::Null => Some("null"),
        Kind::Int => Some("int"),
        Kind::String => Some("string"),
        Kind::Array => Some("array"),
        _ => None,
    }
}

fn contradicts(passed: &Type, hint: &Hint) -> bool {
    let Some(class) = passed.class.as_deref().filter(|class| *class != "mixed") else {
        return false;
    };
    let name = match hint {
        Hint::Nullable(hint) => return contradicts(passed, hint),
        Hint::Name(name) => name.as_str(),
        _ => return false,
    };

    match (is_class_name(class), is_class_name(name)) {
        (true, true) => false,
        (true, false) => name != "object",
        (false, true) => true,
        (false, false) => class != name && !matches!((class, name), ("int" | NUMBER, "float") | (NUMBER, "int")),
    }
}

fn is_class_name(name: &str) -> bool {
    !["mixed", NUMBER, "object", "array", "iterable", "int", "string", "bool", "float", "null", "true", "false"].contains(&name)
}

fn hint_name(hint: &Hint) -> Option<String> {
    match hint {
        Hint::Name(name) if !matches!(name.to_ascii_lowercase().as_str(), "self" | "static" | "parent") => Some(name.clone()),
        Hint::Nullable(hint) => hint_name(hint).map(|name| format!("?{name}")),
        _ => None,
    }
}

fn is_class_hint(hint: &Hint) -> bool {
    match hint {
        Hint::Name(name) => is_class_name(name),
        Hint::Nullable(hint) => is_class_hint(hint),
        _ => false,
    }
}

fn is_computed(key: &Expr) -> bool {
    !is_literal(key) && !matches!(key.node, Node::Variable(_))
}

fn writes(expression: &Expr, variable: &str) -> bool {
    let mentions = |target: &Expr| target.any(&mut |node| matches!(node, Node::Variable(other) if other == variable));
    expression.any(&mut |node| match node {
        Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => mentions(target),
        Node::Function { arguments, .. } if is_write(node) => arguments.iter().any(|argument| mentions(&argument.value)),
        Node::Invoke { .. } => true,
        _ => false,
    })
}

fn is_plain_text(expression: &Expr) -> bool {
    matches!(&expression.node, Node::String(text) if !text.starts_with(|symbol: char| symbol.is_ascii_digit() || symbol.is_whitespace() || "+-.".contains(symbol)))
}

pub fn is_loosely_equal(left: &Expr, left_kind: &Type, right: &Expr, right_kind: &Type) -> bool {
    let is_same = left_kind.kind == right_kind.kind && !left_kind.nullable && !right_kind.nullable;
    let is_safe = left_kind.is(&[Kind::Int, Kind::Bool, Kind::Enum]) || left_kind.kind == Kind::String && (is_plain_text(left) || is_plain_text(right));

    is_same && is_safe
}

fn mirrored(operator: Operator) -> Operator {
    match operator {
        Operator::Less => Operator::Greater,
        Operator::LessOrEqual => Operator::GreaterOrEqual,
        Operator::Greater => Operator::Less,
        Operator::GreaterOrEqual => Operator::LessOrEqual,
        other => other,
    }
}

fn comparison(operator: Operator, value: &str, constant: &str) -> Option<String> {
    Some(match operator {
        Operator::Identical => format!("KnownIdentical({value}, {constant})"),
        Operator::NotIdentical => format!("KnownNegation(KnownIdentical({value}, {constant}))"),
        Operator::Equal => format!("KnownEqual({value}, {constant})"),
        Operator::NotEqual => format!("KnownNegation(KnownEqual({value}, {constant}))"),
        Operator::Less => format!("KnownLess({value}, {constant})"),
        Operator::GreaterOrEqual => format!("KnownNegation(KnownLess({value}, {constant}))"),
        Operator::Greater => format!("KnownLess({constant}, {value})"),
        Operator::LessOrEqual => format!("KnownNegation(KnownLess({constant}, {value}))"),
        _ => return None,
    })
}

fn equal(left: &str, left_kind: &Type, right: &str, right_kind: &Type, at: &At) -> Result<String> {
    if is_null_test(left_kind, right_kind) {
        return Ok(format!("({left} = {right})"));
    }
    if left_kind.is_opaque() || right_kind.is_opaque() {
        return Err(Error::at(at, "The compared value is not known"));
    }
    if [left_kind, right_kind].iter().any(|kind| kind.kind == Kind::Mixed && kind.class.as_deref() == Some("float")) {
        return unsupported(at, "comparison of a float");
    }
    let is_error = |kind: &Type, other: &Type| kind.kind == Kind::Throwable && other.is(&[Kind::Throwable, Kind::Mixed]);
    if is_error(left_kind, right_kind) || is_error(right_kind, left_kind) {
        return unsupported(at, "comparison of exceptions");
    }
    let is_open = left_kind.is(&[Kind::Null, Kind::Mixed, Kind::Ambiguous]) || right_kind.is(&[Kind::Null, Kind::Mixed, Kind::Ambiguous]);
    let is_different = left_kind.kind != right_kind.kind && !is_open;

    Ok(match () {
        _ if is_different && left_kind.nullable && right_kind.nullable => format!("({left} = Null /\\ {right} = Null)"),
        _ if is_different => tla::boolean(false).into(),
        _ if left_kind.is(&[Kind::Mixed, Kind::Array, Kind::Ambiguous]) || right_kind.is(&[Kind::Mixed, Kind::Array, Kind::Ambiguous]) => {
            format!("Same({left}, {right})")
        }
        _ => format!("({left} = {right})"),
    })
}

fn is_arithmetic(operator: Operator) -> bool {
    use Operator::{Add, BitAnd, BitOr, BitXor, Divide, Modulo, Multiply, Power, ShiftLeft, ShiftRight, Subtract};

    matches!(operator, Add | Subtract | Multiply | Divide | Modulo | Power | BitAnd | BitOr | BitXor | ShiftLeft | ShiftRight)
}

pub(crate) fn constant_interval(expression: &Expr) -> Option<i128> {
    match &expression.node {
        Node::Int(seconds) => Some(seconds_interval(*seconds)),
        Node::Negate(value) => match value.node {
            Node::Int(seconds) => Some(seconds_interval(-seconds)),
            _ => None,
        },
        Node::String(text) => {
            let words: Vec<_> = text.split_whitespace().collect();
            let mut pairs = words.chunks(2).map(|pair| match pair {
                [number, unit] => Some(i128::from(number.parse::<i64>().ok()?) * milliseconds(unit)?),
                _ => None,
            });
            pairs.try_fold(0, |total: i128, pair| total.checked_add(pair?)).filter(|_| !words.is_empty())
        }
        Node::StaticMethod { class, name, arguments } if class == "DateInterval" && name == "createFromDateString" => {
            arguments.first().and_then(|argument| constant_interval(&argument.value))
        }
        Node::StaticMethod { class, name, arguments } if class == "Carbon\\CarbonInterval" => match &arguments[..] {
            [Argument { value: Expr { node: Node::Int(number), .. }, .. }] => Some(i128::from(*number) * milliseconds(name)?),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn seconds_interval(seconds: i64) -> i128 {
    let seconds = i128::from(seconds);
    if seconds >= 0 {
        return seconds * 1000;
    }
    let minutes = seconds.div_euclid(60);
    let hours = minutes.div_euclid(60);
    let days = hours.div_euclid(24);
    let days = if days % 7 == 0 { days } else { days % 7 };
    (days * 86_400 + hours % 24 * 3600 + minutes % 60 * 60 + seconds % 60) * 1000
}

fn milliseconds(unit: &str) -> Option<i128> {
    Some(match unit.trim_end_matches('s') {
        "millisecond" => 1,
        "second" => 1000,
        "minute" => 60_000,
        "hour" => 3_600_000,
        "day" => 86_400_000,
        "week" => 604_800_000,
        _ => return None,
    })
}

fn outside_the_range(at: &At) -> Error {
    Error::at(at, format!("The value of the expression is outside the integer range of the model, from -{0} to {0}", tla::LARGEST_INTEGER))
}

fn agreed(operator: &str, value: String, guesses: usize, given: &str) -> String {
    if guesses == 0 { value } else { format!("{operator}(LAMBDA guess : {value}, {given})") }
}

fn tests(answers: &[(String, String)]) -> String {
    match answers {
        [] => tla::boolean(false).into(),
        answers => answers.iter().map(|(test, _)| test.as_str()).collect::<Vec<_>>().join(" \\/ "),
    }
}

fn more_rounds(at: &At) -> String {
    format!("more than {MOST_ROUNDS} rounds of the loop in {}", place(at))
}

fn is_constant(expression: &Expr) -> bool {
    match &expression.node {
        Node::Negate(value) => matches!(value.node, Node::Int(_)),
        node => is_literal(expression) || matches!(node, Node::ClassConstant { .. }),
    }
}

fn without_line_breaks(source: &str) -> String {
    if ["/*", "//", "#", "<<<"].iter().any(|start| source.contains(start)) {
        return source.into();
    }
    let mut text = String::new();
    let mut quote = None;
    let mut symbols = source.chars();
    while let Some(symbol) = symbols.next() {
        match quote {
            None if symbol.is_whitespace() => {
                if !text.ends_with(' ') {
                    text.push(' ');
                }
                continue;
            }
            None if matches!(symbol, '\'' | '"') => quote = Some(symbol),
            Some(end) if symbol == end => quote = None,
            _ => {}
        }
        text.push(symbol);
        if quote.is_some() && symbol == '\\' {
            text.extend(symbols.next());
        }
    }

    text
}

fn suspends_each_round(body: &[Statement]) -> bool {
    for statement in body {
        let ends_round = match &statement.kind {
            StatementKind::Expression(Expr { node: Node::Assign(_, value), .. }) => matches!(value.node, Node::Yield(_)),
            StatementKind::Expression(expression) => matches!(expression.node, Node::Yield(_)),
            StatementKind::Return(_) | StatementKind::Break(_) => true,
            StatementKind::Block(inner) => suspends_each_round(inner),
            StatementKind::If { clauses, otherwise } => clauses.iter().all(|(_, inner)| suspends_each_round(inner)) && suspends_each_round(otherwise),
            _ => false,
        };
        if ends_round {
            return true;
        }
        let mut continues = false;
        statement.walk(&mut |inner| continues |= matches!(inner.kind, StatementKind::Continue(_)));
        if continues {
            return false;
        }
    }

    false
}

fn range_message(at: &At) -> String {
    tla::string(&outside_the_range(at).to_string())
}

fn symbol(operator: Operator) -> &'static str {
    match operator {
        Operator::Add => "+",
        Operator::Subtract => "-",
        Operator::Multiply => "*",
        Operator::Divide => "/",
        Operator::Modulo => "%",
        Operator::Power => "**",
        Operator::BitAnd => "&",
        Operator::BitOr => "|",
        Operator::BitXor => "^",
        Operator::ShiftLeft => "<<",
        Operator::ShiftRight => ">>",
        Operator::Spaceship => "<=>",
        Operator::InstanceOf => "instanceof",
        Operator::Xor => "xor",
        Operator::Concat => ".",
        Operator::Coalesce => "??",
        Operator::Equal => "==",
        Operator::NotEqual => "!=",
        Operator::Identical => "===",
        Operator::NotIdentical => "!==",
        Operator::Less => "<",
        Operator::LessOrEqual => "<=",
        Operator::Greater => ">",
        Operator::GreaterOrEqual => ">=",
        Operator::And => "&&",
        Operator::Or => "||",
    }
}

fn is_this(expression: &Expr) -> bool {
    matches!(&expression.node, Node::Variable(name) if name == "this")
}

fn missing_method(class: &str, name: &str) -> Error {
    Error::Project(format!("The method {class}::{name}() does not exist."))
}
