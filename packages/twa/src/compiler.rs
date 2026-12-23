use crate::ast::{
    Argument, Arm, At, Case, Cast, Catch, ClassKind, Expr, Function, Hint, Item, Kind as StatementKind, Node, Operator, Parameter, Part, Shape, Statement,
};
use crate::error::{Action, CANNOT_CHECK, CHILD_STUB, Error, Nesting, Result, UNTYPED_RESULT};
use crate::project::{Project, attribute, is_built_in_function, short_name};
use crate::routine::{Block, Control, Frame, Link, Place, Routine};
use crate::tla;
use crate::types::{
    ACTIVITY_PROXY, CHILD_PROXY, ENCODED_VALUES, Environment, Kind, MIXED_CANCELLATION, Misbinding, NEXUS_FAILURE, NEXUS_HANDLE, NEXUS_PROXY, OperationId,
    PROMISE, STANDARD_OBJECT, StubOptions, Type, Types, WORKFLOW, argument, bind, check_type, decodes_objects, has_object, is_described_function, is_mutex,
    is_unknown_array, mismatch, of_value, variadic,
};
use crate::value::parse_value;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Subject<'a> = (&'a Type, &'a dyn Fn(&str) -> String);

const NO_CATCH: &str = "";
pub const PHP_ERROR: &str = "PhpError";
const SDK_INVALID_ARGUMENT: &str = "Temporal\\Exception\\InvalidArgumentException";
const PROMISE_INTERFACE: &str = "React\\Promise\\PromiseInterface";
const UNTYPED_ACTIVITY: &str = "Temporal\\Workflow\\ActivityStubInterface";
const UNTYPED_CHILD: &str = "Temporal\\Workflow\\ChildWorkflowStubInterface";
const WORKFLOW_OBJECT: &str = "Object(1)";
const CONSTRUCTOR: &str = "__construct";
pub(crate) const OPAQUE: &str = "Opaque";
const TEXT_FUNCTIONS: [&str; 8] = ["sprintf", "trim", "strtolower", "strtoupper", "strlen", "mb_strlen", "str_contains", "str_starts_with"];
pub const PROPERTY_ORIGIN: &str = "property:";
pub const OPERATION_ORIGIN: &str = "operation:";
pub const RESULT_ORIGIN: &str = "result";
const NULL: &str = "Null";
const UNINITIALIZED: &str = "Uninitialized";
const MARSHALLER: &str = "Temporal\\Internal\\Marshaller\\Meta\\";
const LENGTH_EXCEPTION: &str = "React\\Promise\\Exception\\LengthException";
const APPLICATION_FAILURE: &str = "Temporal\\Exception\\Failure\\ApplicationFailure";
const FAILURE: &str = "Temporal\\Exception\\Failure\\TemporalFailure";

const ACTIVITY_WAITS: i64 = 0;
const ACTIVITY_ABANDONS: i64 = 2;
const UNTYPED_NEXUS: &str = "Temporal\\Workflow\\NexusServiceStubInterface";
const NEXUS_CANCELLATIONS: [&str; 5] = ["WaitCompleted", "Abandon", "TryCancel", "WaitRequested", "WaitCompleted"];
const OPERATION_FAILURES: &str = r#"{"ActivityFailure", "ChildWorkflowFailure", "NexusOperationFailure"}"#;
const CHILD_WAITS: i64 = 0;
const CHILD_TRIES: i64 = 2;
const RETURN_TYPE: Action = Action::Change("a declared return type");

type Continuation<'c, 'a> = &'c mut dyn FnMut(&mut Compiler<'a>) -> Result<String>;

enum Level {
    Pure(String, String),
    Choice(Place, String),
}

pub struct Compiler<'a> {
    project: &'a Project,
    types: &'a Types<'a>,
    replay: bool,
    pub blocks: IndexMap<String, Block>,
    block_numbers: HashMap<String, usize>,
    pub routines: Vec<Routine>,
    pub conditions: IndexMap<String, String>,
    pub results: IndexMap<String, Vec<Type>>,
    pub children: HashSet<String>,
    pub throwables: IndexMap<String, String>,
    pub foreign_ids: Vec<At>,
    pub assumptions: Vec<String>,
    pub result_sites: Vec<(At, String)>,
    pub versioned: bool,
    pub caught: IndexMap<String, String>,
    literals: Vec<Literal>,
    yielded: *const Expr,
    pub scopes: bool,
    pub positions: IndexMap<String, Vec<String>>,
    located: HashSet<(String, String)>,
    pub origins: IndexMap<String, Vec<String>>,
    variables: HashMap<String, Vec<String>>,
    main: Option<Rc<Function>>,
    continuations: usize,
    source: &'static str,
    shortened: Option<At>,
    pushed: bool,
    unset: Vec<(String, String, String)>,
    read: Vec<(String, String, At)>,
    block: Option<String>,
    catch: String,
    pure: bool,
    checked_conditions: Vec<*const Function>,
    bound: usize,
}

struct Literal {
    function: Rc<Function>,
    captures: Vec<String>,
    entries: Vec<String>,
}

struct Initialization<'c> {
    class: &'c str,
    handler: &'c Rc<Function>,
    arguments: &'c [Value],
    constructs: bool,
    swallows: bool,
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

fn identity(at: &At) -> Function {
    let name = String::from("value");
    let parameter = Parameter { at: at.clone(), name: name.clone(), hint: None, default: None, variadic: false, by_reference: false, promoted: false };
    let value = Expr { at: at.clone(), node: Node::Variable(name) };

    Function {
        at: at.clone(),
        shape: Shape::Arrow,
        name: String::new(),
        attributes: vec![],
        parameters: vec![parameter],
        uses: vec![],
        result: None,
        doc_result: None,
        templates: vec![],
        body: vec![Statement { at: at.clone(), kind: StatementKind::Return(Some(value)) }],
        is_abstract: false,
        is_static: true,
        is_public: true,
        is_private: false,
    }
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

fn is_replaying(node: &Node) -> bool {
    matches!(node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name == "isReplaying")
}

fn replay_in_condition(condition: &Expr) -> Option<&Expr> {
    match &condition.node {
        Node::Not(value) => replay_in_condition(value),
        Node::Binary(Operator::And | Operator::Or, left, right) => replay_in_condition(left).or_else(|| replay_in_condition(right)),
        _ => replay_decides(condition, false),
    }
}

fn replay_decides(expression: &Expr, deciding: bool) -> Option<&Expr> {
    match &expression.node {
        node if is_replaying(node) => deciding.then_some(expression),
        Node::Assign(target, value) | Node::Compound(_, target, value) => replay_decides(target, deciding).or_else(|| replay_decides(value, true)),
        Node::Binary(Operator::And | Operator::Or | Operator::Coalesce, left, right) => replay_decides(left, true).or_else(|| replay_decides(right, true)),
        Node::Ternary { condition, then, otherwise } => {
            replay_decides(condition, true).or_else(|| replay_decides(then, deciding)).or_else(|| replay_decides(otherwise, deciding))
        }
        Node::Match { .. } => expression.children().into_iter().find_map(|child| replay_decides(child, true)),
        Node::New { arguments, .. }
        | Node::Method { arguments, .. }
        | Node::StaticMethod { arguments, .. }
        | Node::Function { arguments, .. }
        | Node::Invoke { arguments, .. } => {
            let owner = expression.children().into_iter().take(expression.children().len() - arguments.len());
            owner
                .map(|child| replay_decides(child, deciding))
                .chain(arguments.iter().map(|argument| replay_decides(&argument.value, true)))
                .find_map(|found| found)
        }
        _ => expression.children().into_iter().find_map(|child| replay_decides(child, deciding)),
    }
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

fn unsupported<T>(at: &At, reason: impl std::fmt::Display) -> Result<T> {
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
        Node::Function { name, fallback, .. } => ["array_shift", "array_pop"].contains(&fallback.as_deref().unwrap_or(name).to_ascii_lowercase().as_str()),
        _ => false,
    }
}

fn target_variable(target: &Expr) -> Option<&str> {
    match &target.node {
        Node::Variable(name) => Some(name),
        Node::Property { owner, .. } => target_variable(owner),
        Node::Index { array, .. } => target_variable(array),
        _ => None,
    }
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
            throwables: IndexMap::new(),
            foreign_ids: vec![],
            assumptions: vec![],
            result_sites: vec![],
            versioned: false,
            caught: IndexMap::new(),
            literals: vec![],
            yielded: std::ptr::null(),
            scopes: false,
            positions: IndexMap::new(),
            located: HashSet::new(),
            origins: IndexMap::new(),
            variables: HashMap::new(),
            main: None,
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
            bound: 0,
        }
    }

    pub fn workflow(&mut self, class: &str, handler: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, handler)?;
        self.main = Some(method.clone());
        let environment = self.entry_environment(class, &method, arguments)?;
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: true, swallows: false };
        let routine = self.routine(environment, None, true, false, Some(&initialization))?;

        Ok(format!("{routine}({})", self.entry_arguments(&scope, &method, arguments)?))
    }

    pub fn handler(&mut self, class: &str, name: &str, arguments: &[Value], swallows: bool) -> Result<String> {
        let method = self.entry_method(class, name)?;
        let environment = self.entry_environment(class, &method, arguments)?;
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: false, swallows };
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

        self.handler(class, name, arguments, false)
    }

    pub fn query(&mut self, class: &str, name: &str, method: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, method)?;
        for parameter in &method.parameters {
            if self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object {
                return unsupported(&parameter.at, "object argument of a query");
            }
        }
        let environment = self.entry_environment(class, &method, arguments)?;
        let frame = Frame::new(environment.clone(), 0, Link::None, None);
        let parameters = method.parameters.iter().map(|parameter| parameter.name.clone());
        frame.bindings.borrow_mut().extend(parameters.zip(self.entry_values(&environment.scope, &method, arguments)?));
        let outer = (self.block.take(), std::mem::replace(&mut self.pure, true));
        let value = self.pure_body(&method.body, &[], &Rc::new(frame));
        (self.block, self.pure) = outer;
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

        shown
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
                    (Some(default), _) if self.types.is_unknown_constant(default, &property.scope) => {
                        self.assume_unknown(&format!("the default value of the property {}::${}", property.scope, property.name), &default.at);
                        OPAQUE.into()
                    }
                    (Some(default), _) => self.constant(default, &property.scope)?,
                    (None, Some(_)) if !property.is_hooked => UNINITIALIZED.into(),
                    _ => NULL.into(),
                };
                fields.push((property.name, value));
            }
        }

        Ok(fields)
    }

    fn entry_method(&self, class: &str, name: &str) -> Result<Rc<Function>> {
        self.project.method(class, name)?.ok_or_else(|| Error::Project(format!("The method {class}::{name}() does not exist.")))
    }

    fn entry_environment(&self, class: &str, method: &Rc<Function>, arguments: &[Value]) -> Result<Rc<Environment>> {
        let mut parameters = HashMap::new();
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            if declared.is(&[Kind::Object, Kind::Enum]) && parameter.variadic {
                return unsupported(&parameter.at, "object argument of a handler");
            }
            let given = if parameter.variadic { arguments.get(position..).unwrap_or_default() } else { arguments.get(position..=position).unwrap_or_default() };
            if given.iter().any(has_object) && decodes_objects(parameter.hint.as_ref(), &declared) {
                let reason = format!("Unsupported argument ${} that the SDK gives as an object of the class stdClass", parameter.name);
                return Err(Error::refused(&parameter.at, reason, &Action::Do("Declare the parameter type array, so that the SDK gives an array")));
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
            if arguments.get(position).is_none() && parameter.default.is_none() {
                parameters.insert(parameter.name.clone(), Type::unknown(&declared));
                continue;
            }
            let value = arguments.get(position).filter(|_| declared.is(&[Kind::Mixed, Kind::Array]) && declared.class.is_none());
            parameters.insert(parameter.name.clone(), value.map_or(declared, of_value));
        }

        Ok(Environment::new(class, self.project.scope(class, method)?, method.clone(), parameters, None))
    }

    fn entry_arguments(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<String> {
        let values = ["0".to_string()].into_iter().chain(self.entry_values(scope, method, arguments)?);

        Ok(values.collect::<Vec<_>>().join(", "))
    }

    fn entry_values(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<Vec<String>> {
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            result.push(match (arguments.get(position), &parameter.default) {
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
                (Some(value), _) => tla::literal(value),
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
        let outer = (self.block.take(), std::mem::take(&mut self.catch), std::mem::take(&mut self.pure));

        let entry = self.block_at(&environment, &function.at);
        let index = self.routines.len();
        self.routines.push(Routine::new(entry.clone()));
        self.block = Some(entry.clone());
        let link = if creator.is_some() { Link::Creator } else { Link::None };
        let frame = Rc::new(Frame { exports, ..Frame::new(environment, index, link, creator.cloned()) });

        let mut names = if binds_this { vec!["this".to_string()] } else { vec![] };
        names.extend(self.captures(&function, creator)?);
        names.extend(function.parameters.iter().map(|parameter| parameter.name.clone()));
        for (position, name) in names.into_iter().enumerate() {
            let slot = self.routines[index].slot(&name, Some(format!("p{}", position + 1)));
            frame.slots.borrow_mut().insert(name, slot);
        }

        if let Some(initialization) = initialization {
            self.hydrate_arguments(initialization, &frame)?;
            if initialization.constructs {
                self.initialize(initialization, &frame)?;
                let main = self.next(&frame, &function.at);
                self.finish("main", vec![("next", tla::string(&main))], &[&main], &main, &function.at)?;
            }
        }
        let dispatch = initialization.filter(|_| !function.is_generator()).map(|initialization| (self.next(&frame, &function.at), initialization.swallows));
        if let Some((root, _)) = &dispatch {
            self.catch = root.clone();
        }
        self.body(&frame, &function.at)?;
        if let Some((root, swallows)) = dispatch {
            self.dispatch_error(root, swallows, &frame, &function.at)?;
        }
        (self.block, self.catch, self.pure) = outer;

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

    fn dispatch_error(&mut self, root: String, swallows: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        self.block = Some(root);
        self.catch = NO_CATCH.into();
        let mut sets = vec![self.subclasses("TypeError")];
        if swallows {
            sets.push(self.subclasses(SDK_INVALID_ARGUMENT));
        }
        let (caught, other) = (self.next(frame, at), self.next(frame, at));
        let error = self.error();
        self.branch(&format!("{error}.class \\in ({})", sets.join(" \\cup ")), &caught, &other, &caught, at)?;
        self.step(&format!("[{} EXCEPT !.phpError = IF @ = Null /\\ {error}.class \\in PhpErrors THEN {error} ELSE @]", self.state()), at)?;
        if swallows {
            self.finish_return(NULL.into(), false, frame, at)?;
        } else {
            let wrapped = format!("Throwable({}, {error}.message, {error})", tla::string(short_name(SDK_INVALID_ARGUMENT)));
            self.throw(wrapped, frame, at)?;
        }
        self.block = Some(other);

        self.throw(error, frame, at)
    }

    fn initialize(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<()> {
        let Some(constructor) = self.project.method(initialization.class, CONSTRUCTOR)? else {
            return Ok(());
        };
        let mut values = vec![];
        if attribute([&constructor.attributes], "Temporal\\Workflow\\WorkflowInit").is_some() {
            for (parameter, given) in constructor.parameters.iter().zip(&initialization.handler.parameters) {
                values.push((parameter.name.clone(), self.read(&given.name, frame, &given.at)?));
            }
        }
        let environment = self.entry_environment(initialization.class, &constructor, initialization.arguments)?;
        self.inline(environment, &values, None, frame, &initialization.handler.at, Link::Call)?;

        Ok(())
    }

    fn hydrate_arguments(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<()> {
        for (position, parameter) in initialization.handler.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            let (Some(class), Some(value)) = (declared.class.as_ref().filter(|_| declared.kind == Kind::Object), initialization.arguments.get(position)) else {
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
                (None, Some(default)) => Field::Literal(self.constant(default, &property.scope)?),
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
            (Some(Hint::Other | Hint::Generic(..)), _) => return unsupported(at, format_args!("property {class}::${name} of a union type in an argument")),
        };

        if fits { Ok(literal) } else { refused() }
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
            _ => function.uses.iter().filter(|item| !item.by_reference).map(|item| item.name.clone()).collect::<Vec<_>>(),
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
        self.declare_references(function, frame);
        let mut values = vec!["c".to_string()];
        let captures = self.captures(function, Some(frame))?;
        for name in &captures {
            values.push(self.read(name, frame, at)?);
        }
        values.extend(self.defaults(function, &frame.environment.scope)?);
        let routine = self.routine(frame.environment.child(function), Some(frame), false, false, None)?;
        self.remember(function, captures, &routine);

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

    fn next(&mut self, frame: &Frame, at: &At) -> String {
        self.block_at(&frame.environment, at)
    }

    fn state(&self) -> String {
        self.block.as_ref().map_or_else(|| "s".into(), |name| self.blocks[name].state.clone())
    }

    fn writable(&mut self, at: &At) -> Result<&mut Block> {
        match &self.block {
            Some(name) if !self.pure => Ok(&mut self.blocks[name]),
            _ => unsupported(at, "effect in a condition"),
        }
    }

    fn step(&mut self, expression: &str, at: &At) -> Result<()> {
        let block = self.writable(at)?;
        let name = format!("s{}", block.steps.len() + 1);
        block.steps.push(format!("{name} == {expression}"));
        block.state = name;

        Ok(())
    }

    fn store(&mut self, place: &Place, value: &str, at: &At) -> Result<()> {
        self.step(&place.write(&self.state(), value), at)
    }

    fn load(&self, place: &Place) -> String {
        place.read(&self.state())
    }

    fn slot(&mut self, frame: &Frame, name: &str) -> Place {
        Place::new(self.routines[frame.routine].slot(name, None))
    }

    fn finish(&mut self, kind: &str, fields: Vec<(&'static str, String)>, targets: &[&str], next: &str, at: &At) -> Result<()> {
        let block = self.writable(at)?;
        block.exit = vec![("do", tla::string(kind)), ("state", block.state.clone())];
        block.exit.extend(fields);
        block.targets = targets.iter().filter(|target| **target != NO_CATCH).map(ToString::to_string).collect();
        self.block = Some(next.into());

        Ok(())
    }

    fn jump(&mut self, target: &str, next: &str, at: &At) -> Result<()> {
        self.finish("jump", vec![("next", tla::string(target))], &[target], next, at)
    }

    fn branch(&mut self, condition: &str, then: &str, otherwise: &str, next: &str, at: &At) -> Result<()> {
        let target = format!("IF {condition} THEN {} ELSE {}", tla::string(then), tla::string(otherwise));

        self.finish("jump", vec![("next", target)], &[then, otherwise], next, at)
    }

    fn throw(&mut self, error: String, frame: &Frame, at: &At) -> Result<()> {
        let next = self.next(frame, at);
        let catch = self.catch.clone();

        self.finish("throw", vec![("value", error), ("catch", tla::string(&catch))], &[&catch], &next, at)
    }

    fn call(&mut self, name: &str, operation: Vec<(&'static str, String)>, frame: &Frame, at: &At) -> Result<String> {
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
            "signalChild" => Some("SignalExternalWorkflow"),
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

    fn locate(&mut self, command: &str, name: &str, at: &At) {
        let key = position_key(command, name);
        let position = format!("{}:{}", at.file, at.line);
        if self.located.insert((key.clone(), position.clone())) {
            self.positions.entry(key).or_default().push(position);
        }
    }

    fn place(&self, name: &str, frame: &Rc<Frame>) -> Option<Place> {
        if let Some(slot) = frame.slots.borrow().get(name) {
            return Some(Place::new(slot.clone()));
        }
        let parent = frame.parent.as_ref().filter(|_| frame.link != Link::Call)?;
        let is_shared = frame.environment.function.refers(name);
        if !is_shared && !(frame.link == Link::Inline && name == "this") {
            return None;
        }
        let place = self.place(name, parent)?;

        Some(match frame.link {
            Link::Inline => place,
            Link::Condition => Place { base: "closure.up", ..place },
            _ => Place { depth: place.depth + 1, ..place },
        })
    }

    fn declare(&mut self, name: &str, frame: &Rc<Frame>) -> Place {
        if let Some(place) = self.place(name, frame) {
            return place;
        }
        let place = self.slot(frame, name);
        frame.slots.borrow_mut().insert(name.into(), place.slot.clone());

        place
    }

    fn declare_references(&mut self, function: &Function, frame: &Rc<Frame>) {
        for item in function.uses.iter().filter(|item| item.by_reference) {
            self.declare(&item.name, frame);
        }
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
        let deciding = matches!(statement.kind, StatementKind::For { .. } | StatementKind::DoWhile { .. } | StatementKind::Switch { .. });
        let replaying = match &statement.kind {
            StatementKind::If { clauses, .. } => clauses.iter().find_map(|(condition, _)| replay_in_condition(condition)),
            _ => statement.expressions().into_iter().find_map(|expression| replay_decides(expression, deciding)),
        };
        if let Some(call) = replaying {
            let reason =
                "Unsupported Workflow::isReplaying() outside the condition of an if statement, in a place where its value can change what the workflow does";
            return Err(Error::refused(&call.at, reason, &CANNOT_CHECK));
        }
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
            StatementKind::Nothing => Ok(()),
            StatementKind::Unsupported(reason) => unsupported(at, reason),
        }
    }

    fn leave(&mut self, value: Option<&Expr>, reachable: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let kind = value.map_or_else(|| Ok(Kind::Null.into()), |value| self.expression_type(value, &frame.environment))?;
        if let Some(value) = value.filter(|_| self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function))) {
            let origin = self.origin(value, &kind);
            self.record_origin(RESULT_ORIGIN.into(), origin);
        }
        let continuations = self.continuations;
        let mut result = value.map_or_else(|| Ok(NULL.into()), |value| self.expression(value, frame))?;
        let continues = self.continuations > continuations;
        let function = frame.environment.function.clone();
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
        let is_coroutine = frame.returns.is_none();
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
            _ if is_coroutine && self.types.is_unknown(&kind)? => {
                let owner = if frame.environment.function.shape == Shape::Method { "method" } else { "closure" };
                return Err(Error::refused(at, format!("Unsupported value that the model does not know as the result of a {owner}"), &RETURN_TYPE));
            }
            _ if follows && kind.nullable => return unsupported(at, "nullable promise"),
            _ if follows => result = self.promise(result, &kind),
            _ => {}
        }
        if frame.exports {
            result = self.export(result, &kind, at)?;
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
        let replaying = clauses.iter().position(|(condition, _)| condition.any(&mut is_replaying));
        if let Some(first) = replaying {
            let guarded = clauses[first..].iter().flat_map(|(_, body)| body).chain(otherwise);
            for statement in guarded {
                self.check_without_effect(statement, frame)?;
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
            let condition = self.truth(condition, frame)?;
            self.branch(&condition, &then, &next, &then, at)?;
            self.statements(body, frame)?;
            self.jump(&end, &next, at)?;
        }
        self.statements(otherwise, frame)?;

        self.jump(&end, &end, at)
    }

    fn check_without_effect(&self, statement: &Statement, frame: &Rc<Frame>) -> Result<()> {
        if let StatementKind::Block(body) = &statement.kind {
            return body.iter().try_for_each(|statement| self.check_without_effect(statement, frame));
        }
        if let StatementKind::Expression(Expr { node: Node::Method { owner, arguments, .. }, .. }) = &statement.kind
            && self.types.of(owner, &frame.environment)?.kind == Kind::Logger
            && !arguments.iter().any(|argument| argument.value.any(&mut is_effect))
        {
            return Ok(());
        }
        let action = Action::Do("The code under Workflow::isReplaying() must have no effect");
        Err(Error::refused(&statement.at, "Unsupported effect under Workflow::isReplaying()", &action))
    }

    fn repeat(&mut self, init: &[Expr], conditions: &[Expr], advance: &[Expr], body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        for expression in init {
            self.expression(expression, frame)?;
        }
        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let mut condition = tla::boolean(true).to_string();
        for expression in conditions {
            condition = self.truth(expression, frame)?;
        }
        self.branch(&condition, &inner, &end, &inner, at)?;
        self.looped(body, &end, &next, frame)?;
        self.jump(&next, &next, at)?;
        for expression in advance {
            self.expression(expression, frame)?;
        }

        self.jump(&head, &end, at)
    }

    fn repeat_after(&mut self, body: &[Statement], condition: &Expr, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let (head, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        self.looped(body, &end, &next, frame)?;
        self.jump(&next, &next, at)?;
        let condition = self.truth(condition, frame)?;

        self.branch(&condition, &head, &end, &end, at)
    }

    fn looped(&mut self, body: &[Statement], exit: &str, next: &str, frame: &Rc<Frame>) -> Result<()> {
        frame.controls.borrow_mut().push(Control::Loop { exit: exit.into(), next: next.into() });
        self.statements(body, frame)?;
        frame.controls.borrow_mut().pop();

        Ok(())
    }

    fn iterate(&mut self, array: &Expr, key: Option<&Expr>, value: &Expr, body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let kind = self.types.of(array, &frame.environment)?;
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
        let (items, index) = (self.slot(frame, "items"), self.slot(frame, "index"));
        let array = self.expression(array, frame)?;
        self.store(&items, &array, at)?;
        self.store(&index, "1", at)?;

        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let condition = format!("{} <= Len({})", self.load(&index), self.load(&items));
        self.branch(&condition, &inner, &end, &inner, at)?;
        let entry = format!("{}[{}]", self.load(&items), self.load(&index));
        self.assign(value, format!("{entry}.value"), &kind.element_or_mixed(), frame)?;
        if let Some(key) = key {
            let entry = format!("{}[{}]", self.load(&items), self.load(&index));
            self.assign(key, format!("{entry}.key"), &Kind::Mixed.into(), frame)?;
        }
        self.looped(body, &end, &next, frame)?;
        self.jump(&next, &next, at)?;
        let following = format!("{} + 1", self.load(&index));
        self.store(&index, &following, at)?;
        self.jump(&head, &end, at)?;
        self.store(&items, NULL, at)?;

        self.store(&index, NULL, at)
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
            check_loose(subject, &kind, condition, &other, &case.at)?;
            let test = equal(&self.load(&place), &kind, &value, &other, &case.at)?;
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
            self.statements(&catch.body, frame)?;
            self.leave_guard(&end, &next, finally.is_some(), frame, at)?;
        }

        if let (Some(rethrow), Some(finally)) = (rethrow, finally) {
            self.jump(&rethrow, &rethrow, at)?;
            frame.controls.borrow_mut().pop();
            let saved = self.slot(frame, "error");
            self.store(&saved, &self.error(), at)?;
            let replaced = self.next(frame, at);
            self.catch = replaced.clone();
            self.statements(finally, frame)?;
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

    fn error(&self) -> String {
        format!("{}.scopes[c].error", self.state())
    }

    fn leave_guard(&mut self, end: &str, next: &str, has_finally: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let depth = frame.controls.borrow().len() - usize::from(has_finally);

        self.unwind(frame, depth, &mut |compiler| compiler.jump(end, next, at))
    }

    fn subclasses(&mut self, class: &str) -> String {
        let name = format!("Subclasses_{}", tla::identifier(class));
        self.caught.insert(name.clone(), class.into());

        name
    }

    fn unset(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let Node::Index { array, key: Some(key) } = &value.node else {
            return unsupported(&value.at, "unset");
        };
        if self.types.of(key, &frame.environment)?.is_opaque() {
            return unsupported(&value.at, "unset of an array element with a key that the model does not know");
        }
        let values = self.operands(&[array, key], frame)?;
        self.shortened.get_or_insert_with(|| value.at.clone());

        self.assign(array, format!("Without({}, {})", values[0], self.key(key, &values[1], frame)?), &Type::list(None), frame)
    }

    fn assign(&mut self, target: &Expr, value: String, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let at = &target.at;
        match &target.node {
            Node::Variable(name) => self.write(name, value, frame, at),
            Node::Property { owner, name, nullsafe: false } => {
                let value = self.check_assigned(owner, name, value, kind, frame, at)?;
                if let Type { kind: Kind::Object, class: Some(class), .. } = self.types.of(owner, &frame.environment)?
                    && let Some(property) = self.project.property(&class, name)?
                {
                    self.types.learn_property(&property, kind.clone())?;
                }
                self.check_readonly(owner, name, frame, at)?;
                let owner = self.object(owner, frame)?;
                self.step(&format!("[{} EXCEPT !.heap[{owner}.object].{} = {value}]", self.state(), tla::identifier(name)), at)
            }
            Node::Index { .. } => {
                let resolved = self.target(target, false, frame)?;
                self.write_target(&resolved, value, kind, frame)
            }
            Node::Array(items) => {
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
                        let element = format!("Get({}, {key})", self.load(&source));
                        self.assign(value, element, &kind, frame)?;
                    }
                }
                Ok(())
            }
            _ => unsupported(at, "assignment"),
        }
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
            Target::Element(array, container, key) => {
                let holder = self.types.of(array, &frame.environment)?;
                let scalar = tla::string("Cannot use a scalar value as an array");
                if holder.kind == Kind::Int && !holder.nullable {
                    return self.raise("Error", scalar, frame, &array.at).map(drop);
                }
                if is_unknown_array(&holder) || self.has_unknown_key(key, frame)? {
                    self.key_of(key, frame)?;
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
                } else if holder.nullable || holder.kind == Kind::Never || uninitialized || matches!(container.as_ref(), Target::Element(..)) {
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
                || constructor.body.iter().take_while(|statement| !matches!(statement.kind, StatementKind::Return(_))).any(is_assigned)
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
            Hint::Generic(..) | Hint::Other => Ok(None),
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

    fn values(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<Vec<String>> {
        self.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
    }

    fn breaks(&mut self, expression: &Expr, frame: &Rc<Frame>) -> bool {
        !self.pure && !is_literal(expression) && self.attempt(frame, &mut |compiler| compiler.expression(expression, frame)).is_none()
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
        let mut parts = vec![];
        expression.walk(&mut |part| parts.push(part));
        for part in parts {
            let is_change = match &part.node {
                Node::Method { owner, name, .. } => {
                    let holder = self.types.of(owner, &frame.environment)?;
                    let setter = match holder.class.as_deref() {
                        Some(class) => self.types.is_setter(class, name)?,
                        None => false,
                    };
                    holder.kind == Kind::Object && !setter && self.changes(part, frame)
                }
                Node::StaticMethod { class, .. } => ["self", "static", "parent"].contains(&class.as_str()) && self.changes(part, frame),
                Node::Invoke { .. } | Node::Yield(_) | Node::YieldFrom(_) => self.changes(part, frame),
                node => is_write(node),
            };
            if is_change {
                return unsupported(&part.at, "change in a value that the model does not contain");
            }
        }

        Ok(())
    }

    fn attempt(&mut self, frame: &Rc<Frame>, compile: Continuation<'_, 'a>) -> Option<String> {
        let pure = std::mem::replace(&mut self.pure, true);
        let bindings = frame.bindings.borrow().clone();
        let assumed = self.assumptions.len();
        let result = compile(self).ok();
        if result.is_none() {
            self.assumptions.truncate(assumed);
        }
        self.pure = pure;
        *frame.bindings.borrow_mut() = bindings;

        result
    }

    fn expression_type(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Type> {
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
            Node::Method { owner, name, .. } if matches!(name.as_str(), "then" | "otherwise" | "always") => {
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

    fn truth_of(&self, expression: &Expr, value: String, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.expression_type(expression, &frame.environment)?;

        Ok(match kind.kind {
            Kind::Bool if kind.nullable => format!("({value} = TRUE)"),
            Kind::Bool => value,
            Kind::Int => format!("({value} \\notin {{0, Null}})"),
            Kind::String => format!("({value} \\notin {{\"\", \"0\", Null}})"),
            Kind::Array => format!("({value} \\notin {{<<>>, Null}})"),
            Kind::Null => tla::boolean(false).into(),
            Kind::Object | Kind::Enum | Kind::Throwable | Kind::Promise | Kind::Scope | Kind::Closure | Kind::Deferred | Kind::Child | Kind::NexusHandle => {
                format!("({value} /= Null)")
            }
            Kind::Opaque => return Err(self.unknown_condition(expression, &frame.environment)?),
            other => return Err(Error::at(&expression.at, format!("The condition uses the type {other}"))),
        })
    }

    fn expression(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(at)) };
        let kind = self.expression_type(expression, &frame.environment)?;
        if kind.is_static() && !matches!(expression.node, Node::Assign(..)) {
            self.static_value(expression, frame)?;
            return Ok(NULL.into());
        }

        match &expression.node {
            Node::ClassConstant { name, .. } if kind.is_opaque() => {
                self.assume_unknown(&format!("the value of the constant {name}"), at);
                Ok(OPAQUE.into())
            }
            Node::StaticProperty { name, .. } if kind.is_opaque() => {
                self.assume_unknown(&format!("the value of the static property ${name}"), at);
                Ok(OPAQUE.into())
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
            Node::Variable(name) => self.read(name, frame, at),
            Node::Assign(target, value) => self.assignment(target, value, frame),
            Node::Compound(operator, target, value) => self.compound(*operator, target, value, &kind, frame),
            Node::Increment { target, .. } if self.changes_target(target, frame) => unsupported(at, "change in the target of an assignment"),
            Node::Increment { target, step, prefix } => {
                let counted = self.expression_type(target, &frame.environment)?;
                if counted.kind != Kind::Int || counted.nullable || counted.is_opaque() {
                    return unsupported(at, "increment of a value that is not an int");
                }
                let old = self.expression(target, frame)?;
                self.assign(target, format!("Plus({old}, {step}, {})", range_message(at)), &Kind::Int.into(), frame)?;
                if *prefix { self.expression(target, frame) } else { Ok(old) }
            }
            Node::Property { owner, name, nullsafe } => self.property(owner, name, *nullsafe, &kind, false, frame),
            Node::Index { array, key } => match key {
                Some(key) if !kind.is_opaque() => {
                    let values = self.operands(&[array, key], frame)?;
                    Ok(format!("Get({}, {})", values[0], self.key(key, &values[1], frame)?))
                }
                Some(key) => self.opaque(&[array, key], frame),
                None => self.opaque(&[array], frame),
            },
            Node::Yield(value) => self.suspend(value.as_deref(), frame, at),
            Node::YieldFrom(value) => self.delegate(value, frame),
            Node::Binary(operator @ (Operator::And | Operator::Or), left, right) => self.logical(left, right, *operator == Operator::And, frame, at),
            Node::Binary(Operator::Coalesce, left, right) => self.coalesce(left, right, frame, at),
            Node::Binary(operator, left, right) => {
                if let Ok(value) = self.project.evaluate(expression, frame.environment.constant_scope(expression))
                    && tla::outside_the_model(&value).is_some()
                {
                    return Err(outside_the_range(at));
                }
                self.binary(*operator, left, right, &kind, frame, at)
            }
            Node::Negate(value) => {
                let value = self.expression(value, frame)?;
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
                let error = self.expression(error, frame)?;
                self.throw(error, frame, at)?;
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
            Node::Unsupported(reason) => unsupported(at, reason),
            Node::Unpack(_) => unsupported(at, "argument unpacking"),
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

        match cast {
            _ if kind.is_opaque() => Ok(OPAQUE.into()),
            Cast::String => text(value, &kind, &expression.at),
            _ if kind.kind == Kind::Int && !kind.nullable => Ok(value),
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
        if kind.is_static() {
            self.static_value(value, frame)?;
            return Ok(NULL.into());
        }
        let early = self.changes(value, frame) || self.changes(target, frame);
        let resolved = self.target(target, early, frame)?;
        let origin = self.origin(value, &kind);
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
                if kind.is_opaque() { OPAQUE.into() } else { self.operate(operator, target, value, vec![left, right], frame, at)? }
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
        let holder = self.types.of(owner, &frame.environment)?;
        if holder.is_opaque() {
            return self.opaque(&[owner], frame);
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
                false if holder.nullable => unsupported(&owner.at, "property of an enum that can be null"),
                false => Ok(format!("Get({value}, {})", tla::key(name))),
            };
        }
        for class in holder.class.iter().chain(&holder.classes) {
            if let Some((unset, _, shape)) = self.unset.iter().find(|(other, field, _)| field == name && self.related(other, class)) {
                let reason = format!("Unsupported read of the property {unset}::${name} that the JSON value does not set");
                return Err(Error::refused(&owner.at, reason, &Action::Give(shape)));
            }
            self.read.push((class.clone(), name.into(), owner.at.clone()));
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
        let value = value.map_or_else(|| Ok(NULL.into()), |value| self.expression(value, frame))?;
        let is_awaited = kind.is(&[Kind::Promise, Kind::Scope, Kind::Deferred, Kind::Generator]);
        let is_unknown = kind.is(&[Kind::Mixed, Kind::Ambiguous, Kind::Closure]);
        if kind.kind == Kind::Never {
            return Ok(value);
        }
        if kind.is_opaque() {
            return unsupported(at, "yield of a value that the model does not know");
        }
        if is_unknown || is_awaited && kind.nullable || is_mutex(&kind) {
            return unsupported(at, format_args!("yield of the type {}", kind.kind));
        }
        let mode = match kind.kind {
            Kind::Promise | Kind::Deferred => "promise",
            Kind::Scope => "scope",
            Kind::Generator => "generator",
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

        let value = match mode {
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
        let into = self.slot(frame, "t");
        let next = self.next(frame, at);
        let catch = self.catch.clone();
        let fields = vec![
            ("kind", tla::string(mode)),
            ("value", value),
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
            [] => crate::model::object_alternatives(self.project, class, self.types.wide_alternatives())?,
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

    fn delegate(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<String> {
        if let Node::Method { owner, name, arguments } = &value.node {
            let kind = self.types.of(owner, &frame.environment)?;
            if let (Kind::Object, Some(class)) = (kind.kind, &kind.class) {
                if !self.project.method_at(&value.at, class, name)?.is_generator() {
                    return unsupported(&value.at, "yield from a method that is not a generator");
                }
                let owner = self.object(owner, frame)?;
                return self.inline_method(class, name, owner, arguments, frame, &value.at);
            }
        }

        unsupported(&value.at, "yield from")
    }

    fn logical(&mut self, left: &Expr, right: &Expr, is_and: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match self.types.absent_test(left, &frame.environment)? {
            Some(truth) if truth != is_and => return Ok(tla::boolean(truth).into()),
            Some(_) => return self.truth(right, frame),
            None => {}
        }
        if !self.changes(right, frame) {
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
        if self.types.of(left, &frame.environment)?.is_opaque() {
            if self.changes(right, frame) {
                return unsupported(&right.at, "change in a value that the model does not contain");
            }
            return self.opaque(&[left], frame);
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
        if kind.is_opaque() {
            if operator == Operator::Concat {
                self.takes_unknown_text(left, frame)?;
                self.takes_unknown_text(right, frame)?;
            }
            return Ok(OPAQUE.into());
        }

        self.operate(operator, left, right, values, frame, at)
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
        let symbol = match operator {
            Operator::Concat => {
                let [first, second] = &kinds;
                return Ok(concatenate(&[text(values[0].clone(), first, &left.at)?, text(values[1].clone(), second, &right.at)?]));
            }
            Operator::Equal | Operator::NotEqual | Operator::Identical | Operator::NotIdentical => {
                let is_loose = matches!(operator, Operator::Equal | Operator::NotEqual);
                if is_loose {
                    check_loose(left, &kinds[0], right, &kinds[1], at)?;
                }
                let test = equal(&values[0], &kinds[0], &values[1], &kinds[1], at)?;
                let is_negated = matches!(operator, Operator::NotEqual | Operator::NotIdentical);
                return Ok(if is_negated { format!("~{test}") } else { test });
            }
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Less => "<",
            Operator::LessOrEqual => "<=",
            Operator::Greater => ">",
            Operator::GreaterOrEqual => ">=",
            Operator::Coalesce | Operator::And | Operator::Or => return unsupported(at, "operator"),
        };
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
            _ => return Ok(format!("(Rank({first}, {second}) {symbol} Rank({second}, {first}))")),
        };

        Ok(format!("{checked}(Number({first}), Number({second}), {})", range_message(at)))
    }

    fn isset(&mut self, expressions: &[Expr], frame: &Rc<Frame>) -> Result<String> {
        let mut conditions = vec![];
        for expression in expressions {
            if expressions.len() > 1 && self.changes(expression, frame) {
                return unsupported(&expression.at, "change in isset()");
            }
            if self.types.of(expression, &frame.environment)?.is_opaque() {
                return Err(Error::at(&expression.at, "The value is not known"));
            }
            conditions.push(format!("({} /= Null)", self.quiet(expression, frame)?));
        }

        Ok(format!("({})", conditions.join(" /\\ ")))
    }

    fn instance_of(&mut self, expression: &Expr, class: &str, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;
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

        Ok(if kind.nullable { format!("({value} /= Null /\\ {test})") } else { format!("({test})") })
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
        if matches!(subject.node, Node::Bool(true)) {
            return self.arms(None, arms, default, frame, at);
        }
        let kind = self.expression_type(subject, &frame.environment)?;
        if self.pure {
            let value = self.expression(subject, frame)?;
            return self.arms(Some((&kind, &|_| value.clone())), arms, default, frame, at);
        }
        let place = self.subject(subject, frame, at)?;

        self.arms(Some((&kind, &|state| place.read(state))), arms, default, frame, at)
    }

    fn arms(&mut self, subject: Option<Subject>, arms: &[Arm], default: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut levels = vec![];
        for arm in arms {
            let mut remaining = arm.conditions.as_slice();
            while !remaining.is_empty() {
                let length = remaining.iter().skip(1).position(|condition| self.changes(condition, frame)).map_or(remaining.len(), |index| index + 1);
                let (part, later) = remaining.split_at(length);
                remaining = later;
                let mut conditions = vec![];
                for condition in part {
                    if subject.is_none() && self.types.absent_test(condition, &frame.environment)? == Some(false) {
                        continue;
                    }
                    conditions.push(match subject {
                        None => self.truth(condition, frame)?,
                        Some((kind, value)) => {
                            let other = self.expression(condition, frame)?;
                            equal(&value(&self.state()), kind, &other, &self.types.of(condition, &frame.environment)?, &condition.at)?
                        }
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
                let message = match subject {
                    Some((kind, _)) if kind.kind == Kind::Enum => OPAQUE.to_string(),
                    Some((_, read)) => format!("Unhandled({})", read(&self.state())),
                    None => "Unhandled(TRUE)".to_string(),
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

    fn raise(&mut self, class: &str, message: String, frame: &Frame, at: &At) -> Result<String> {
        self.locate(PHP_ERROR, short_name(class), at);
        let error = format!("Throwable({}, {message}, Null)", self.throwable(class)?);
        self.throw(error, frame, at)?;

        Ok(NULL.into())
    }

    fn throwable(&mut self, class: &str) -> Result<String> {
        let name = short_name(class);
        let known = self.throwables.entry(name.into()).or_insert_with(|| class.into());
        if known != class {
            return Err(Error::Project(format!("The classes {class} and {known} have the same short name.")));
        }

        Ok(tla::string(name))
    }

    fn promise(&self, value: String, kind: &Type) -> String {
        match kind.kind {
            Kind::Scope => format!("{}.scopes[{value}.scope].promise", self.state()),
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
                    let documented = match (&kind.objects, &property.doc) {
                        (Objects::None, Some(doc)) if kind.kind == Kind::Array => types.documented_elements(doc).ok()?,
                        _ => Objects::None,
                    };
                    let is_class = property.hint.as_ref().is_some_and(is_class_hint);
                    let value = format!("Initialized({field})");
                    let mut item = match documented {
                        Objects::None => Self::show(types, &kind.objects, &value, state, &path, public, marshalled && is_class)?,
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

    fn payload(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        let mut result = vec![];
        for (value, expression) in self.operands(expressions, frame)?.into_iter().zip(expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            result.push(self.export(value, &kind, &expression.at)?);
        }

        Ok(tla::sequence(result))
    }

    fn argument_payload(&mut self, class: &str, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
        let expressions: Vec<_> = arguments.iter().map(|argument| &argument.value).collect();
        if arguments.iter().all(|argument| argument.name.is_none()) {
            return self.payload(&expressions, frame).map(Some);
        }
        let method = self.project.method_at(at, class, name)?;
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Overwrites(name, at)) => {
                return unsupported(&at, format_args!("named argument ${name} for a parameter that a positional argument gives"));
            }
            Err(Misbinding::Unknown(name, at)) => return unsupported(&at, format_args!("named argument ${name} that the method does not declare")),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let mut values = vec![];
        for (value, expression) in self.operands(&expressions, frame)?.into_iter().zip(&expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            values.push(self.export(value, &kind, &expression.at)?);
        }
        let lineage = self.project.lineage(class)?;
        let scope = lineage.iter().find(|owner| owner.methods.iter().any(|other| Rc::ptr_eq(other, &method))).map_or(class, |owner| &owner.name);
        let mut ordered = vec![];
        for (parameter, given) in method.parameters.iter().zip(bound) {
            let value = match (given, &parameter.default) {
                (Some(index), _) => values[index].clone(),
                (None, Some(default)) => {
                    let value = self.project.evaluate(default, scope)?;
                    if tla::outside_the_model(&value).is_some() {
                        return Err(outside_the_range(&default.at));
                    }
                    self.export(tla::literal(&value), &of_value(&value), &default.at)?
                }
                (None, None) => return unsupported(at, format_args!("call without the argument ${}, which has no default value", parameter.name)),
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
        let class = match (kind.kind, &kind.class) {
            (Kind::Deferred, _) => return self.call("deferred", vec![], frame, at),
            (Kind::Throwable, _) => return self.create_throwable(class, arguments, frame, at),
            (Kind::Object, Some(class)) => class,
            (Kind::Opaque, _) => return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame),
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
        let has_constructor = self.project.find(class)?.is_some_and(|class| class.methods.iter().any(|method| method.name == CONSTRUCTOR));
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
        let message = match values.get("message") {
            None if has_constructor => OPAQUE.into(),
            None => tla::string(""),
            Some(message) if class == APPLICATION_FAILURE => {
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

        Ok(format!("Throwable({}, {message}, {})", self.throwable(class)?, values.remove("previous").unwrap_or_else(|| NULL.into())))
    }

    fn overwrites(&mut self, name: &str, frame: &Frame, at: &At) -> Result<String> {
        self.raise("Error", tla::string(&format!("Named parameter ${name} overwrites previous argument")), frame, at)
    }

    fn arguments(&mut self, scope: &str, method: &Function, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<Vec<(String, String)>>> {
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name) | Misbinding::Overwrites(name, _)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Unknown(name, _)) => return self.raise("Error", tla::string(&format!("Unknown named parameter ${name}")), frame, at).map(|_| None),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let values = self.values(arguments, frame)?;
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            if parameter.by_reference {
                return unsupported(&parameter.at, "parameter by reference");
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
                let rest = values.iter().skip(position).enumerate();
                result.push((parameter.name.clone(), tla::sequence(rest.map(|(key, value)| tla::entry(&key.to_string(), value)))));
                continue;
            }
            let value = match (bound[position], &parameter.default) {
                (Some(index), _) => {
                    let passed = self.types.of(&arguments[index].value, &frame.environment)?;
                    if let Some(hint) = &parameter.hint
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

        let mut slots = HashMap::new();
        for (name, value) in values {
            if !self.types.variable(name, &environment)?.is_static() {
                let place = self.slot(caller, name);
                self.store(&place, value, at)?;
                slots.insert(name.clone(), place.slot);
            }
        }
        if let Some(object) = object {
            slots.insert("this".into(), object.slot.clone());
        }
        let end = self.next(caller, at);
        let result = self.slot(caller, "t");
        let mut frame = Frame::new(environment, caller.routine, link, Some(caller.clone()));
        frame.slots = slots.into();
        frame.returns = Some((end.clone(), result.clone()));
        let frame = Rc::new(frame);

        if function.name == CONSTRUCTOR {
            self.promote(&function, &frame)?;
        }
        self.body(&frame, at)?;
        self.block = Some(end);

        Ok(self.load(&result))
    }

    fn promote(&mut self, constructor: &Function, frame: &Rc<Frame>) -> Result<()> {
        for parameter in constructor.parameters.iter().filter(|parameter| parameter.promoted) {
            let kind = self.types.variable(&parameter.name, &frame.environment)?;
            if let Some(property) = self.project.property(&frame.environment.scope, &parameter.name)? {
                self.types.learn_property(&property, kind.clone())?;
            }
            if !kind.is_static() {
                let (id, value) = (self.read("this", frame, &parameter.at)?, self.read(&parameter.name, frame, &parameter.at)?);
                self.step(&format!("[{} EXCEPT !.heap[{id}.object].{} = {value}]", self.state(), tla::identifier(&parameter.name)), &parameter.at)?;
            }
        }

        Ok(())
    }

    fn inline_method(&mut self, class: &str, name: &str, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let method = self.project.method_at(at, class, name)?;
        let environment = self.types.call(class, &method, arguments, &frame.environment)?;
        let object = if owner == WORKFLOW_OBJECT {
            None
        } else {
            let object = self.slot(frame, "this");
            self.store(&object, &owner, at)?;
            Some(object)
        };
        let Some(values) = self.arguments(&environment.scope, &method, arguments, frame, at)? else { return Ok(NULL.into()) };

        self.inline(environment, &values, object.as_ref(), frame, at, Link::Call)
    }

    fn pure_method(&mut self, class: &str, name: &str, owner: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let method = self.project.method_at(at, class, name)?;
        if frame.runs(&method) {
            return unsupported(at, "recursion");
        }
        let environment = self.types.call(class, &method, arguments, &frame.environment)?;
        let Some(values) = self.arguments(&environment.scope, &method, arguments, frame, at)? else { return Ok(NULL.into()) };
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
        let result = value.map_or_else(|| Ok(NULL.into()), |value| self.expression(value, frame))?;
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
        let holder = self.expression_type(owner, &frame.environment)?;
        if let Some(class) = &holder.class
            && self.types.is_setter(class, name)?
        {
            for argument in arguments {
                self.check_dropped(&argument.value, frame)?;
            }
            return self.expression(owner, frame);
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
            return self.opaque(&call_parts(owner, arguments), frame);
        }
        if holder.is_static() {
            self.expression(owner, frame)?;
        }
        match (holder.kind, &holder.class) {
            (Kind::Promise, _) if matches!(name, "then" | "otherwise" | "always") => {
                let promise = format!("{}.promise", self.expression(owner, frame)?);
                let mut success = NULL.into();
                let mut failure = NULL.into();
                if arguments.is_empty() || arguments.len() > if name == "then" { 2 } else { 1 } {
                    return unsupported(at, "promise callback arguments");
                }
                for (index, argument) in arguments.iter().enumerate() {
                    if name == "then" && matches!(argument.value.node, Node::Null) {
                        continue;
                    }
                    let Node::Closure(function) = &argument.value.node else { return unsupported(at, "promise callback") };
                    let rejected = name == "otherwise" || index == 1;
                    if function.is_generator()
                        || function.parameters.len() > usize::from(name != "always")
                        || function.parameters.iter().any(|p| p.by_reference || p.variadic || rejected && p.hint.is_some())
                        || self.types.returned(&frame.environment.child(function))?.is(&[Kind::Scope, Kind::Promise, Kind::Generator])
                    {
                        return unsupported(at, "promise callback");
                    }
                    let callback = self.pure_closure(&argument.value, frame, true)?;
                    if rejected {
                        failure = callback;
                    } else if name != "always" {
                        success = callback;
                    }
                }
                self.call("then", vec![("promise", promise), ("success", success), ("failure", failure)], frame, at)
            }
            (Kind::Activity, Some(class)) => {
                let (activity, _, local) = self.project.activity(at, class, name)?;
                if local && !holder.options.local {
                    return unsupported(at, format_args!("local activity {class} with options that are not LocalActivityOptions"));
                }
                if !local && holder.options.local {
                    return unsupported(at, format_args!("activity {class} without #[LocalActivityInterface] with LocalActivityOptions"));
                }
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                for argument in arguments {
                    let origin = self.origin(&argument.value, &self.types.of(&argument.value, &frame.environment)?);
                    self.record_origin(format!("{OPERATION_ORIGIN}{activity}"), origin);
                }
                self.start_activity(&activity, payload, holder.options, kind, frame, at)
            }
            (Kind::Activity, None) if name == "execute" && holder.options.local => unsupported(at, "untyped activity stub with LocalActivityOptions"),
            (Kind::Activity, None) if name == "execute" => self.execute_activity(arguments, holder.options, kind, frame, at),
            (Kind::Child, None) => {
                let stub = format!("{}.object", self.expression(owner, frame)?);
                if name == "signal" {
                    let signal = self.name_argument(arguments, "name", frame, at)?;
                    let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
                    return self.call("signalChild", vec![("stub", stub), ("name", tla::string(&signal)), ("args", payload)], frame, at);
                }
                let workflow = holder.options.workflow.clone().unwrap_or_default();
                let payload = self.array_payload(argument(arguments, 0, "args"), frame)?;
                self.start_child(&workflow, vec![("args", payload), ("stub", stub)], holder.options.clone(), kind, frame, at)
            }
            (Kind::Child, Some(class)) => {
                let stub = format!("{}.object", self.expression(owner, frame)?);
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                let workflow = self.project.workflow(class)?;
                if workflow.handler == name {
                    return self.start_child(&workflow.name, vec![("args", payload), ("stub", stub)], holder.options, kind, frame, at);
                }
                let Some((signal, _)) = workflow.signals.iter().find(|(_, method)| method == name) else {
                    return Err(Error::at(at, format!("The signal {class}::{name}() does not exist")));
                };
                self.call("signalChild", vec![("stub", stub), ("name", tla::string(signal)), ("args", payload)], frame, at)
            }
            (Kind::Nexus, Some(class)) => {
                let operation = self.project.nexus_operation(at, class, name)?.0;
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
                let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
                let name = self.project.workflow(class)?.name;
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
            (Kind::Scope, _) if name == "isCancelled" => {
                let scope = self.expression(owner, frame)?;
                Ok(format!("{}.scopes[{scope}.scope].cancelled", self.state()))
            }
            (Kind::Scope, _) if name == "cancel" => {
                let scope = self.expression(owner, frame)?;
                let reason = argument(arguments, 0, "reason").map_or_else(|| Ok(NULL.into()), |reason| self.expression(reason, frame))?;
                self.call("cancel", vec![("scope", format!("{scope}.scope")), ("reason", reason)], frame, at)
            }
            (Kind::Throwable, _) if kind.is_opaque() => {
                if name == "getMessage"
                    && let Node::Method { owner, name, .. } = &owner.node
                    && name == "getPrevious"
                {
                    let error = self.expression(owner, frame)?;
                    let failures = self.subclasses(FAILURE);
                    return Ok(format!(
                        r#"(LET failure == {error} IN IF failure.class \in {OPERATION_FAILURES} /\ failure.previous /= Null /\ failure.previous.class = "ApplicationFailure" THEN ApplicationMessage("", failure.previous.message, FALSE) ELSE IF failure.previous \in {{Null, Opaque}} THEN Opaque ELSE IF failure.previous.class \in {failures} THEN Opaque ELSE failure.previous.message)"#
                    ));
                }
                if name == "getMessage" {
                    let error = self.expression(owner, frame)?;
                    let failures = self.subclasses(FAILURE);
                    return Ok(format!(r#"(LET error == {error} IN IF error.class \in {failures} THEN Opaque ELSE error.message)"#));
                }
                Ok(OPAQUE.into())
            }
            (Kind::Throwable, _) if matches!(name, "getOriginalMessage" | "getType" | "isNonRetryable") => {
                let decoded = match &owner.node {
                    Node::Method { owner: wrapper, name, .. } if name == "getPrevious" => {
                        let wrapper = self.expression(wrapper, frame)?;
                        format!(r#"{wrapper}.class \in {OPERATION_FAILURES} /\ failure.class = "ApplicationFailure""#)
                    }
                    _ => "FALSE".into(),
                };
                let error = self.expression(owner, frame)?;
                let unknown = |what: &str, value: &str| {
                    format!(
                        r#"IF Assert(FALSE, "The model does not know the {what} of this exception. To check this code, give the option \"engine\": \"run\".") THEN {value} ELSE {value}"#
                    )
                };
                let wrapped = r#"failure /= Null /\ failure.class \in {"ActivityFailure", "ChildWorkflowFailure"}"#;
                Ok(match name {
                    "getOriginalMessage" => format!(
                        r#"(LET failure == {error} IN IF {wrapped} THEN "" ELSE IF failure /= Null /\ (failure.class \in {{"CanceledFailure", "NexusOperationFailure"}} \/ ({decoded})) THEN failure.message ELSE {})"#,
                        unknown("original message", r#""""#)
                    ),
                    "getType" => format!(r#"(LET failure == {error} IN IF failure /= Null /\ ({decoded}) THEN "" ELSE {})"#, unknown("type", r#""""#)),
                    _ => format!(r#"(LET failure == {error} IN IF failure /= Null /\ ({decoded}) THEN FALSE ELSE {})"#, unknown("retry setting", "FALSE")),
                })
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
                    "getPrevious" => format!("{}.previous", values[0]),
                    _ => NULL.into(),
                })
            }
            (Kind::Object, Some(class)) if !self.project.is_own(class) && kind.is(&[Kind::Activity, Kind::Child]) => {
                self.opaque(&call_parts(owner, arguments), frame)
            }
            (Kind::Object, Some(class)) => {
                let owner = self.object(owner, frame)?;
                self.user_method(class, name, owner, arguments, frame, at)
            }
            _ if self.types.has_unknown_result(&holder, name)? => {
                self.assume_unknown(&format!("the result of {name}()"), at);
                self.opaque(&call_parts(owner, arguments), frame)
            }
            _ => unsupported(at, format_args!("method {name}() of the type {}", holder.kind)),
        }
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
        self.remember(&environment.function, binds_this.then(|| "this".to_string()).into_iter().collect(), &routine);

        Ok(format!("{routine}({})", values.join(", ")))
    }

    fn remember(&mut self, function: &Rc<Function>, captures: Vec<String>, routine: &str) {
        let entry = routine.trim_start_matches("New_").to_string();
        match self.literals.iter_mut().find(|literal| Rc::ptr_eq(&literal.function, function)) {
            Some(literal) => literal.entries.push(entry),
            None => self.literals.push(Literal { function: function.clone(), captures, entries: vec![entry] }),
        }
    }

    fn user_method(&mut self, class: &str, name: &str, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let method = self.project.method_at(at, class, name)?;
        if method.is_generator() {
            let binds_this = owner != WORKFLOW_OBJECT;
            let is_split = binds_this && self.splits(arguments, frame);
            let owner = self.hold(owner, is_split, frame, at)?;
            let Some(values) = self.arguments(&self.project.scope(class, &method)?, &method, arguments, frame, at)? else { return Ok(NULL.into()) };
            self.writable(at)?;
            if frame.runs(&method) {
                return unsupported(at, "recursion");
            }
            let environment = self.types.call(class, &method, arguments, &frame.environment)?;
            let routine = self.routine(environment, None, false, binds_this, None)?;
            let owner = self.held(&owner);
            let passed = ["0".to_string()].into_iter().chain(binds_this.then_some(owner)).chain(values.into_iter().map(|(_, value)| value));
            return Ok(format!("{routine}({})", passed.collect::<Vec<_>>().join(", ")));
        }
        if self.pure {
            return self.pure_method(class, name, &owner, arguments, frame, at);
        }

        match self.attempt(frame, &mut |compiler| compiler.pure_method(class, name, &owner, arguments, frame, at)) {
            Some(value) => Ok(value),
            None => self.inline_method(class, name, owner, arguments, frame, at),
        }
    }

    fn execute_activity(&mut self, arguments: &[Argument], options: StubOptions, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let name = self.name_argument(arguments, "name", frame, at)?;
        let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;

        self.start_activity(&name, payload, options, kind, frame, at)
    }

    fn name_argument(&self, arguments: &[Argument], name: &str, frame: &Frame, at: &At) -> Result<String> {
        match argument(arguments, 0, name) {
            Some(value) => self.project.text(value, &frame.environment.scope),
            None => Err(Error::at(at, format!("The argument ${name} has no value"))),
        }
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
        self.record_results(name, kind, at)?;
        if options.mixes_local {
            return unsupported(at, "variable that gets local and other activity stubs");
        }
        if options.local {
            return self.call("localActivity", vec![("name", tla::string(name)), ("args", payload)], frame, at);
        }
        if options.mixes_attempts {
            return unsupported(at, "variable that gets activity stubs with different retry limits");
        }
        if options.unknown_attempts && self.types.lost_attempts() > 0 {
            self.assume(format!(
                "The tool does not know the retry limit of the activity {name} in {}. It checks every count of lost attempts that the option lostAttempts permits.",
                place(at)
            ));
        }
        let attempts = options.attempts.filter(|attempts| *attempts > 0).unwrap_or(0);
        if tla::outside_the_model(&attempts.into()).is_some() {
            return Err(outside_the_range(at));
        }
        if [Some(ACTIVITY_ABANDONS), Some(MIXED_CANCELLATION)].contains(&options.cancellation) {
            return unsupported(at, "cancellation type of an activity");
        }
        let waits = tla::boolean(options.cancellation == Some(ACTIVITY_WAITS));

        let mut fields = vec![("name", tla::string(name)), ("args", payload), ("wait", waits.into()), ("attempts", attempts.to_string())];
        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => fields.push(("activityId", tla::string(&id))),
            OperationId::Unknown => return Err(Error::refused(at, "The activity ID is not constant", &CANNOT_CHECK)),
            OperationId::Foreign => self.foreign_ids.push(at.clone()),
        }
        self.call("activity", fields, frame, at)
    }

    fn start_child(
        &mut self,
        name: &str,
        mut operation: Vec<(&'static str, String)>,
        options: StubOptions,
        kind: &Type,
        frame: &Frame,
        at: &At,
    ) -> Result<String> {
        self.record_results(name, kind, at)?;
        self.children.insert(name.into());
        let cancellation = options.cancellation.unwrap_or(CHILD_TRIES);
        if ![CHILD_WAITS, CHILD_TRIES].contains(&cancellation) {
            return unsupported(at, "cancellation type of a child workflow");
        }
        operation.extend([("name", tla::string(name)), ("wait", tla::boolean(cancellation == CHILD_WAITS).into())]);
        self.throwable("LogicException")?;

        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => operation.push(("workflowId", tla::string(&id))),
            OperationId::Unknown => {
                return Err(Error::refused(at, "The child workflow ID is not constant", &CANNOT_CHECK));
            }
            OperationId::Foreign => return Err(Error::refused(at, "Unsupported child workflow stub that a foreign builder makes", &CHILD_STUB)),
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
            return self.raise("InvalidArgumentException", tla::string(&message), frame, at);
        }
        let cancellation = usize::try_from(options.cancellation.unwrap_or(0)).ok().and_then(|value| NEXUS_CANCELLATIONS.get(value));
        let Some(cancellation) = cancellation else { return unsupported(at, "cancellation type of a Nexus operation") };
        let element = kind.element_or_mixed();
        let handle = element.kind == Kind::NexusHandle;
        self.record_results(name, if handle { &element } else { kind }, at)?;
        self.throwable(NEXUS_FAILURE)?;
        let operation = vec![
            ("name", tla::string(name)),
            ("args", payload),
            ("endpoint", tla::string(&endpoint)),
            ("service", tla::string(&service)),
            ("cancellation", tla::string(cancellation)),
            ("handle", tla::boolean(handle).into()),
        ];

        self.call("nexus", operation, frame, at)
    }

    fn static_method(&mut self, class: &str, name: &str, arguments: &[Argument], expression: &Expr, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        if let Some(cases) = self.types.enum_cases(at, class, name, &frame.environment)? {
            return self.expression(&cases, frame);
        }
        match class {
            PROMISE => self.combinator(name, arguments, frame, at),
            WORKFLOW => self.workflow_method(name, arguments, kind, frame, at),
            _ if self.is_foreign(class, frame)? && !self.project.is_own(class) => {
                if self.types.is_unknown(kind)? {
                    return Err(self.unknown_call(at, expression, frame)?);
                }
                self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
            }
            _ if kind.is_opaque() && self.is_foreign(class, frame)? => {
                self.user_method(class, name, NULL.into(), arguments, frame, at)?;
                Ok(OPAQUE.into())
            }
            _ if self.is_foreign(class, frame)? => self.user_method(class, name, NULL.into(), arguments, frame, at),
            _ => {
                let owner = self.read("this", frame, at)?;
                let class = match class {
                    "parent" => self.project.parent(&frame.environment.scope)?,
                    "self" => frame.environment.scope.clone(),
                    "static" => frame.environment.class.clone(),
                    named => named.to_string(),
                };
                self.user_method(&class, name, owner, arguments, frame, at)
            }
        }
    }

    fn is_foreign(&self, class: &str, frame: &Frame) -> Result<bool> {
        Ok(!["self", "parent", "static"].contains(&class) && !self.project.is_a(&frame.environment.class, class)?)
    }

    fn opaque(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        self.operands(expressions, frame)?;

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

    fn combinator(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some(argument) = arguments.first().map(|argument| &argument.value) else {
            return unsupported(at, "call without arguments");
        };
        let kind = self.expression_type(argument, &frame.environment)?;
        let values = self.values(arguments, frame)?;
        let value = &values[0];
        if name == "reject" {
            if kind.kind != Kind::Throwable || kind.nullable {
                return unsupported(at, "non-throwable reason in Promise::reject()");
            }
            return self.call("rejected", vec![("value", value.clone())], frame, at);
        }
        if name == "resolve" {
            if kind.is_opaque() {
                return unsupported(at, "value that the model does not know in Promise::resolve()");
            }
            if kind.is(&[Kind::Promise, Kind::Scope]) {
                return unsupported(at, "promise in Promise::resolve()");
            }
            return self.call("resolved", vec![("value", value.clone())], frame, at);
        }
        let element = kind.element.as_ref().map_or_else(|| Kind::Promise.into(), |element| (**element).clone());
        if kind.kind != Kind::Array || element.nullable || !element.is(&[Kind::Promise, Kind::Scope]) {
            return unsupported(at, format_args!("argument of Promise::{name}()"));
        }
        let index = self.fresh("i");
        let promise = self.promise(format!("{value}[{index}].value"), &element);
        let promises = format!("[{index} \\in 1..Len({value}) |-> {promise}]");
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
            ("newChildWorkflowStub" | "newUntypedChildWorkflowStub", _) => {
                let fields = tla::record(&[("id", "0".into()), ("started", "0".into()), ("result", "0".into())]);
                self.call("new", vec![("fields", fields)], frame, at)
            }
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
                self.start_child(&name, vec![("args", payload), ("stub", "0".into())], options, kind, frame, at)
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
                let Ok(id) = self.name_argument(arguments, "changeId", frame, at) else {
                    return unsupported(at, "change id of getVersion()");
                };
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
                self.call(name, vec![("change", tla::string(&id)), ("minimum", tla::literal(&minimum)), ("maximum", tla::literal(&maximum))], frame, at)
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
            ("runLocked", _) => self.inline_method(WORKFLOW, name, WORKFLOW_OBJECT.into(), arguments, frame, at),
            ("upsertSearchAttributes" | "upsertTypedSearchAttributes" | "upsertMemo", _) => {
                self.operands(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
                let sends = match (name, first.map(|value| &value.node)) {
                    ("upsertTypedSearchAttributes", first) => first.is_some(),
                    (_, Some(Node::Array(items))) => items.iter().flatten().next().is_some(),
                    _ => return unsupported(at, format_args!("array of Workflow::{name}() that is not a literal")),
                };
                if !sends {
                    return Ok(NULL.into());
                }
                let command = match name {
                    "upsertSearchAttributes" => "UpsertWorkflowSearchAttributes",
                    "upsertTypedSearchAttributes" => "UpsertWorkflowTypedSearchAttributes",
                    _ => "UpsertMemo",
                };
                self.locate(command, "", at);
                self.call("upsert", vec![("command", tla::string(command))], frame, at)
            }
            ("allHandlersFinished", _) => Ok(format!("HandlersFinished({})", self.state())),
            ("isReplaying", _) => Ok(format!("{}.replay", self.state())),
            _ => self.opaque(&arguments.iter().map(|argument| &argument.value).filter(|value| !is_options(value)).collect::<Vec<_>>(), frame),
        }
    }

    fn interval(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<Vec<(&'static str, String)>> {
        let kind = self.types.of(expression, &frame.environment)?;
        let constant = match &expression.node {
            Node::StaticProperty { class, name } => match self.types.static_property(&expression.at, class, name, &frame.environment)? {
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
            None if kind.is_opaque() => (self.opaque(&[expression], frame)?, OPAQUE.into()),
            None if kind.kind == Kind::Int => (self.expression(expression, frame)?, "0".into()),
            None => return unsupported(&expression.at, "interval"),
        };

        Ok(vec![("seconds", seconds), ("milliseconds", milliseconds)])
    }

    fn closures(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let mut closures = vec![];
        for (position, argument) in arguments.iter().enumerate() {
            if position == 0
                && let Node::Closure(function) = &argument.value.node
            {
                self.check_condition_reads(function, frame, &argument.value.at)?;
                self.checked_conditions.push(Rc::as_ptr(function));
            }
            if let Node::Closure(function) = &argument.value.node {
                self.check_known_condition(function, frame)?;
            }
            closures.push(self.pure_closure(&argument.value, frame, false)?);
        }

        Ok(tla::sequence(closures))
    }

    fn check_known_condition(&self, function: &Rc<Function>, frame: &Rc<Frame>) -> Result<()> {
        let environment = frame.environment.child(function);
        let mut returned = vec![];
        for statement in &function.body {
            statement.walk(&mut |statement| {
                if let StatementKind::Return(Some(value)) = &statement.kind {
                    returned.push(value);
                }
            });
        }
        for value in returned {
            if self.types.of(value, &environment)?.kind == Kind::Opaque {
                return Err(self.unknown_condition(value, &environment)?);
            }
        }

        Ok(())
    }

    fn unknown_condition(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Error> {
        Ok(match self.types.opaque_source(expression, environment)? {
            Some((origin, action)) => Error::refused(&expression.at, format!("The condition uses a value that the model does not know from {origin}"), &action),
            None => Error::at(&expression.at, format!("The condition uses the type {}", Kind::Opaque)),
        })
    }

    fn pure_closure(&mut self, expression: &Expr, frame: &Rc<Frame>, callback: bool) -> Result<String> {
        let at = &expression.at;
        let Node::Closure(function) = &expression.node else {
            return Err(Error::at(at, "The condition must be a closure literal"));
        };
        self.writable(at)?;
        self.declare_references(function, frame);
        let environment = frame.environment.child(function);
        let label = format!("{}_condition", self.label(&environment, at));
        let name = unique(&label, |name| self.conditions.contains_key(name));

        let condition = Frame::new(environment, frame.routine, Link::Condition, Some(frame.clone()));
        let mut captured = vec![];
        for variable in self.captures(function, Some(frame))? {
            let value = self.read(&variable, frame, at)?;
            condition.bindings.borrow_mut().insert(variable.clone(), format!("closure.vars.{}", tla::identifier(&variable)));
            captured.push((variable, value));
        }

        if callback && let Some(parameter) = function.parameters.first() {
            let gives_object = self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object;
            let argument = if gives_object { "Created(closure.argument)" } else { "closure.argument" };
            condition.bindings.borrow_mut().insert(parameter.name.clone(), argument.into());
        }
        let block = self.block.take();
        self.pure = true;
        let test = self.pure_body(&function.body, &[], &Rc::new(condition));
        self.pure = false;
        self.block = block;
        self.conditions.insert(name.clone(), test?);

        Ok(tla::record(&[("pc", tla::string(&name)), ("up", "c".into()), ("vars", tla::fields(&captured))]))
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
                Node::StaticMethod { class, .. } => ["self", "static", "parent"].contains(&class.as_str()) && self.changes(part, &called),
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
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.of(value, &frame.environment)?, &value.at)?;
            }
        }
        let is_new = matches!(callee.node, Node::Closure(_));
        let closure = if is_new { String::new() } else { self.expression(callee, frame)? };
        let is_split = self.splits(arguments, frame);
        let mut captured = vec![];
        for name in self.captures(&function, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = if is_new { self.read(&name, frame, at)? } else { format!("{closure}.vars.{}", tla::identifier(&name)) };
            captured.push((name, self.hold(value, is_split, frame, at)?));
        }
        let Some(mut values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        values.extend(captured.iter().map(|(name, value)| (name.clone(), self.held(value))));
        let pure = self.attempt(frame, &mut |compiler| {
            let called = Frame::new(environment.clone(), frame.routine, Link::Inline, Some(frame.clone()));
            called.bindings.borrow_mut().extend(values.iter().cloned());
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
        if function.uses.iter().any(|item| item.by_reference) {
            return unsupported(&function.at, "call of a closure with a by-reference capture from another function");
        }
        let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &function)) else {
            return unsupported(&function.at, "call of a closure before the code that creates it");
        };
        let captures = literal.captures.clone();
        for (parameter, given) in function.parameters.iter().zip(bind(&function.parameters, arguments).unwrap_or_default()) {
            if let Some(value) = given.map(|index| &arguments[index].value) {
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.of(value, &frame.environment)?, &value.at)?;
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
            called.bindings.borrow_mut().extend(values.iter().cloned());
            compiler.pure_body(&function.body, &[], &Rc::new(called))
        });

        match pure {
            Some(value) => Ok(value),
            None => self.inline(environment.clone(), &values, None, frame, at, Link::Inline),
        }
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
        self.assume(format!("The tool does not know the value of {value} in {}. It assumes that the value fits the type {name}.", place(at)));

        Ok(true)
    }

    fn assume_unknown(&mut self, value: &str, at: &At) {
        self.assume(format!("The tool does not know {value} in {}. It takes the result as a value that the model does not know.", place(at)));
    }

    fn assume(&mut self, assumption: String) {
        if !self.assumptions.contains(&assumption) {
            self.assumptions.push(assumption);
        }
    }

    fn function(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if !is_built_in_function(name) {
            self.assume(format!(
                "The function {name}() in {} has no source in the project. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error.",
                place(at)
            ));
            return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if !is_described_function(name) {
            self.assume(format!("The tool does not know the function {name}() in {}. It assumes that the call raises no PHP error.", place(at)));
        }
        if arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            let operands: Vec<&Expr> = arguments
                .iter()
                .map(|argument| match &argument.value.node {
                    Node::Unpack(value) => &**value,
                    _ => &argument.value,
                })
                .collect();
            return self.opaque(&operands, frame);
        }
        if let ("count", [counted]) = (name, arguments)
            && self.types.has_unknown_count(&self.types.of(&counted.value, &frame.environment)?)?
        {
            self.assume(format!("The tool does not know the value of the argument of count() in {}. It assumes that count() accepts the value.", place(at)));
            return self.opaque(&[&counted.value], frame);
        }
        let is_integer =
            |number: &Type| !number.nullable && (number.kind == Kind::Int || number.kind == Kind::Opaque && number.class.as_deref() == Some("int"));
        let integers = match name {
            "abs" => 1,
            "min" | "max" | "intdiv" => 2,
            _ => 0,
        };
        for argument in arguments.iter().take(integers) {
            if !is_integer(&self.types.of(&argument.value, &frame.environment)?) {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an integer"));
            }
        }
        let accepts_any = |position: usize| {
            matches!((name, position), ("is_null" | "is_array" | "is_string" | "is_int" | "is_bool" | "in_array", 0) | ("array_fill_keys", 1))
        };
        for (_, argument) in arguments.iter().enumerate().filter(|(position, _)| is_described_function(name) && !accepts_any(*position)) {
            let value = self.types.of(&argument.value, &frame.environment)?;
            if value.kind == Kind::Opaque && matches!(value.class.as_deref(), None | Some("mixed")) {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that the model does not know"));
            }
        }
        if TEXT_FUNCTIONS.contains(&name) {
            for argument in arguments {
                self.takes_unknown_text(&argument.value, frame)?;
            }
        }
        let array_argument = match name {
            "count" | "array_sum" | "array_shift" | "array_pop" | "array_filter" | "array_values" | "array_keys" | "array_slice" | "array_fill_keys" => {
                arguments.first()
            }
            "in_array" | "array_key_exists" => arguments.get(1),
            _ => None,
        };
        if let Some(argument) = array_argument {
            let array = self.types.of(&argument.value, &frame.environment)?;
            let fits = match array.kind {
                Kind::Throwable => name == "count",
                Kind::Array => name != "array_sum" || is_empty(&argument.value) || is_integer(&array.element_or_mixed()),
                Kind::Opaque => kind.kind == Kind::Opaque && !matches!(name, "array_shift" | "array_pop" | "array_filter"),
                _ => false,
            };
            if !fits || array.nullable {
                let expected = if name == "array_sum" { "an array of integers" } else { "an array" };
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not {expected}"));
            }
        }
        match name {
            _ if kind.kind == Kind::Null => {
                self.values(arguments, frame)?;
                return Ok(NULL.into());
            }
            "random_int" => return unsupported(at, "random_int() outside a side effect"),
            "array_filter" => return self.filter(arguments, frame, at),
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
                if merged.nullable || !(merged.kind == Kind::Array || merged.kind == Kind::Opaque && merged.class.as_deref() == Some("array")) {
                    return unsupported(&argument.value.at, "value that is not an array in array_merge() or in array unpacking");
                }
            }
        }
        let values = self.values(arguments, frame)?;
        if let ("intdiv", [dividend, divisor]) = (name, &values[..]) {
            if kind.is_opaque() {
                return unsupported(at, "argument of intdiv() that the model does not know");
            }
            return self.intdiv(dividend, divisor, frame, at);
        }
        if let ("sprintf", Some(Node::String(format))) = (name, arguments.first().map(|argument| &argument.value.node))
            && let required = converted_values(format) + 1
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
            ("array_key_exists", [key, array]) => format!("HasKey({array}, {})", self.key(&arguments[0].value, key, frame)?),
            ("is_null", [value]) => format!("({value} = Null)"),
            ("implode", [glue, array]) => {
                let element = self.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
                if !element.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Mixed]) {
                    return unsupported(&arguments[1].value.at, format_args!("element of the type {} in implode()", element.kind));
                }
                format!("Implode({glue}, Values({array}))")
            }
            ("sprintf", _) => return self.sprintf(arguments, &values, frame, at),
            ("array_values", [array]) => format!("ArrayValues({array})"),
            ("array_keys", [array]) => format!("ArrayKeys({array})"),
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
            ("is_array" | "is_string" | "is_int" | "is_bool", [value]) => {
                let tested = match name {
                    "is_array" => Kind::Array,
                    "is_string" => Kind::String,
                    "is_int" => Kind::Int,
                    _ => Kind::Bool,
                };
                match self.types.of(&arguments[0].value, &frame.environment)? {
                    kind if !kind.is(&[Kind::Array, Kind::String, Kind::Int, Kind::Bool, Kind::Null, Kind::Enum]) => {
                        return unsupported(at, format_args!("arguments of {name}()"));
                    }
                    kind if kind.kind != tested => "FALSE".into(),
                    kind if kind.nullable => format!("({value} /= Null)"),
                    _ if tested == Kind::Int => format!("({value} \\in Int)"),
                    _ => "TRUE".into(),
                }
            }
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

    fn filter(&mut self, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let (array, callback) = match arguments {
            [array] if is_empty(&array.value) => return self.expression(&array.value, frame),
            [array] => (array, Rc::new(identity(at))),
            [array, Argument { value: Expr { node: Node::Closure(callback), .. }, .. }] => (array, callback.clone()),
            _ => return unsupported(at, "array_filter()"),
        };
        let (Shape::Arrow, [parameter]) = (callback.shape, &callback.parameters[..]) else {
            return unsupported(at, "callback of array_filter()");
        };
        let element = self.types.of(&array.value, &frame.environment)?.element_or_mixed();
        let array = self.expression(&array.value, frame)?;
        let entry = self.fresh("entry");
        let parameters = HashMap::from([(parameter.name.clone(), element)]);
        let environment =
            Environment::new(&frame.environment.class, frame.environment.scope.clone(), callback.clone(), parameters, Some(frame.environment.clone()));
        let called = Frame::new(environment, frame.routine, Link::Inline, Some(frame.clone()));
        for name in self.captures(&callback, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = self.read(&name, frame, at)?;
            called.bindings.borrow_mut().insert(name, value);
        }
        called.bindings.borrow_mut().insert(parameter.name.clone(), format!("{entry}.value"));
        let called = Rc::new(called);
        let test = match callback.body.first().map(|statement| &statement.kind) {
            Some(StatementKind::Return(Some(value))) => self.attempt(frame, &mut |compiler| compiler.truth(value, &called)),
            _ => None,
        };

        match test {
            Some(test) => Ok(format!("SelectSeq({array}, LAMBDA {entry} : {test})")),
            None => unsupported(at, "callback of array_filter()"),
        }
    }

    fn take(&mut self, array: &Expr, is_first: bool, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(array, &frame.environment)?;
        let value = self.expression(array, frame)?;
        let (taken, rest) = if is_first {
            (format!("Head({value}).value"), format!("Renumbered(Tail({value}))"))
        } else {
            (format!("{value}[Len({value})].value"), format!("Popped({value})"))
        };
        self.assign(array, format!("(IF {value} = <<>> THEN <<>> ELSE {rest})"), &kind, frame)?;

        Ok(format!("(IF {value} = <<>> THEN Null ELSE {taken})"))
    }

    fn sprintf(&mut self, arguments: &[Argument], values: &[String], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some(Node::String(format)) = arguments.first().map(|argument| &argument.value.node) else {
            return unsupported(at, "format of sprintf()");
        };
        let pieces: Vec<&str> = format.split('%').collect();
        let (first, conversions) = pieces.split_first().unwrap_or((&"", &[]));
        if conversions.iter().any(|piece| !piece.starts_with(['s', 'd'])) {
            return unsupported(at, "format of sprintf()");
        }
        let mut parts: Vec<_> = Some(*first).filter(|piece| !piece.is_empty()).map(tla::string).into_iter().collect();
        for (piece, (argument, value)) in conversions.iter().zip(arguments.iter().zip(values).skip(1)) {
            let kind = self.types.of(&argument.value, &frame.environment)?;
            let (converted, rest) = match (piece.strip_prefix('s'), piece.strip_prefix('d')) {
                (Some(rest), _) => (text(value.clone(), &kind, &argument.value.at)?, rest),
                (_, Some(rest)) => match kind.kind {
                    _ if kind.is_opaque() => (OPAQUE.into(), rest),
                    Kind::Int if kind.nullable => (format!("(IF {value} = Null THEN \"0\" ELSE ToString({value}))"), rest),
                    Kind::Int => (format!("ToString({value})"), rest),
                    Kind::Null => (tla::string("0"), rest),
                    other => return unsupported(&argument.value.at, format_args!("conversion of the type {other} to an integer")),
                },
                _ => return unsupported(at, "format of sprintf()"),
            };
            parts.push(converted);
            parts.extend(Some(rest).filter(|rest| !rest.is_empty()).map(tla::string));
        }

        Ok(concatenate(&parts))
    }
}

fn is_empty(array: &Expr) -> bool {
    matches!(&array.node, Node::Array(items) if items.is_empty())
}

fn converted_values(format: &str) -> usize {
    let mut next = 0;
    let mut most = 0;
    for piece in format.replace("%%", "").split('%').skip(1) {
        let given = piece.split_once('$').and_then(|(position, _)| position.parse().ok());
        next += usize::from(given.is_none());
        most = most.max(given.unwrap_or(next));
    }

    most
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
        Kind::Null => tla::string(""),
        Kind::Mixed => format!("Text({value})"),
        other => return unsupported(at, format_args!("conversion of the type {other} to a string")),
    })
}

fn holds_object(kind: &Type) -> bool {
    kind.kind == Kind::Array && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object || holds_object(element))
}

fn call_parts<'e>(owner: &'e Expr, arguments: &'e [Argument]) -> Vec<&'e Expr> {
    std::iter::once(owner).chain(arguments.iter().map(|argument| &argument.value)).collect()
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
        (false, false) => class != name && (class, name) != ("int", "float"),
    }
}

fn is_class_name(name: &str) -> bool {
    !["mixed", "object", "array", "iterable", "int", "string", "bool", "float", "null", "true", "false"].contains(&name)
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

fn check_loose(left: &Expr, left_kind: &Type, right: &Expr, right_kind: &Type, at: &At) -> Result<()> {
    let is_same = left_kind.kind == right_kind.kind && !left_kind.nullable && !right_kind.nullable;
    let is_safe = left_kind.is(&[Kind::Int, Kind::Bool, Kind::Enum]) || left_kind.kind == Kind::String && (is_plain_text(left) || is_plain_text(right));

    if is_same && is_safe { Ok(()) } else { unsupported(at, "loose comparison") }
}

fn equal(left: &str, left_kind: &Type, right: &str, right_kind: &Type, at: &At) -> Result<String> {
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

fn constant_interval(expression: &Expr) -> Option<i128> {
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
        Node::StaticMethod { class, name, arguments } if class == "Carbon\\CarbonInterval" => match &arguments[..] {
            [Argument { value: Expr { node: Node::Int(number), .. }, .. }] => Some(i128::from(*number) * milliseconds(name)?),
            _ => None,
        },
        _ => None,
    }
}

fn seconds_interval(seconds: i64) -> i128 {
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

fn range_message(at: &At) -> String {
    tla::string(&outside_the_range(at).to_string())
}

fn is_this(expression: &Expr) -> bool {
    matches!(&expression.node, Node::Variable(name) if name == "this")
}
