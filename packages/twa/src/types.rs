use crate::ast::{Argument, At, ClassKind, Expr, Function, Hint, Item, Kind as StatementKind, Node, Operator, Parameter, Shape, Statement};
use crate::compiler::{base, falls_through, is_write};
use crate::error::{Action, DECLARE_RETURN, Error, INSTALL, INSTALL_SDK, NO_RESULT, Result, UNTYPED_RESULT};
use crate::options::{Alternatives, ModelOptions};
use crate::project::{
    NOT_CONSTANT, Project, attribute, built_in_result, has_reference_parameter, is_built_in, is_built_in_function, is_reference_parameter, short_name,
};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

pub const WORKFLOW: &str = "Temporal\\Workflow";
pub const PROMISE: &str = "Temporal\\Promise";
pub const MIXED_CANCELLATION: i64 = -1;
const DOCUMENTED_LISTS: [&str; 4] = ["array", "list", "non-empty-array", "non-empty-list"];
const DEFERRED: &str = "React\\Promise\\Deferred";
const MESSAGE_OF: &str = "message ";
const PROMISE_METHODS: [&str; 7] = ["then", "catch", "finally", "otherwise", "always", "done", "cancel"];
const MUTEX: &str = "Temporal\\Workflow\\Mutex";
const RETRY_OPTIONS: &str = "Temporal\\Common\\RetryOptions";
const SCOPE: &str = "Temporal\\Workflow\\CancellationScopeInterface";
const LOGGER: &str = "Psr\\Log\\LoggerInterface";
const FAILURE: &str = "Temporal\\Exception\\Failure\\TemporalFailure";
pub const ENCODED_VALUES: &str = "Temporal\\DataConverter\\EncodedValues";
const UNTYPED: &str = "mixed";
const VALUES: [&str; 10] = ["int", "string", "bool", "float", "null", "void", "array", "true", "false", "mixed"];
const COMMANDS: [&str; 11] = [
    "Temporal\\Internal\\Workflow\\Proxy",
    "Temporal\\Workflow\\ActivityStubInterface",
    "Temporal\\Workflow\\ChildWorkflowStubInterface",
    "Temporal\\Workflow\\ExternalWorkflowStubInterface",
    "Temporal\\Workflow\\NexusServiceStubInterface",
    NEXUS_HANDLE,
    "React\\Promise\\PromiseInterface",
    DEFERRED,
    SCOPE,
    "Generator",
    "Traversable",
];
const TIME_CLASSES: [&str; 4] = ["DateTimeInterface", "DateTimeImmutable", "DateTimeZone", "DateInterval"];
pub const ACTIVITY_PROXY: &str = "Temporal\\Internal\\Workflow\\ActivityProxy";
pub const CHILD_PROXY: &str = "Temporal\\Internal\\Workflow\\ChildWorkflowProxy";
pub const NEXUS_PROXY: &str = "Temporal\\Internal\\Workflow\\NexusServiceProxy";
pub const NEXUS_HANDLE: &str = "Temporal\\Workflow\\NexusOperationHandle";
pub const NEXUS_FAILURE: &str = "Temporal\\Exception\\Failure\\NexusOperationFailure";
pub const STANDARD_OBJECT: &str = "stdClass";
const STUBS: [&str; 2] = ["Temporal\\Activity\\ActivityInterface", "Temporal\\Workflow\\WorkflowInterface"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    String,
    Bool,
    Null,
    Array,
    Object,
    Throwable,
    Enum,
    Closure,
    Generator,
    Promise,
    Deferred,
    Scope,
    Activity,
    Child,
    Nexus,
    NexusHandle,
    ContinueAsNew,
    Logger,
    Opaque,
    Mixed,
    Never,
    Ambiguous,
}

const HANDLES: [Kind; 14] = [
    Kind::Object,
    Kind::Enum,
    Kind::Closure,
    Kind::Generator,
    Kind::Promise,
    Kind::Deferred,
    Kind::Scope,
    Kind::Activity,
    Kind::Child,
    Kind::Nexus,
    Kind::NexusHandle,
    Kind::ContinueAsNew,
    Kind::Logger,
    Kind::Ambiguous,
];

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Int => "int",
            Self::String => "string",
            Self::Bool => "bool",
            Self::Null => "null",
            Self::Array => "array",
            Self::Object => "object",
            Self::Throwable => "throwable",
            Self::Enum => "enum",
            Self::Closure => "closure",
            Self::Generator => "generator",
            Self::Promise => "promise",
            Self::Deferred => "deferred",
            Self::Scope => "scope",
            Self::Activity => "activity stub",
            Self::Child => "child workflow stub",
            Self::Nexus => "Nexus service stub",
            Self::NexusHandle => "Nexus operation handle",
            Self::ContinueAsNew => "continue as new stub",
            Self::Logger => "logger",
            Self::Opaque => "opaque",
            Self::Mixed => "mixed",
            Self::Never => "never",
            Self::Ambiguous => "ambiguous",
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OperationId {
    #[default]
    Generated,
    Explicit(String),
    Unknown,
    Foreign,
}

#[derive(Clone, Debug, Default)]
pub struct StubOptions {
    pub id: OperationId,
    pub cancellation: Option<i64>,
    pub attempts: Option<i64>,
    pub unknown_attempts: bool,
    pub mixes_attempts: bool,
    pub local: bool,
    pub mixes_local: bool,
    pub workflow: Option<String>,
    pub endpoint: OperationId,
    pub service: OperationId,
}

#[derive(Clone, Default, PartialEq)]
pub enum Objects {
    #[default]
    None,
    One(String),
    Each(Rc<Objects>),
    Keys(Rc<Vec<(String, Objects)>>),
    Unknown,
}

#[derive(Clone)]
pub struct Type {
    pub objects: Objects,
    pub kind: Kind,
    pub class: Option<String>,
    pub element: Option<Rc<Type>>,
    pub options: StubOptions,
    pub closures: Vec<Rc<Environment>>,
    pub nullable: bool,
    pub classes: Vec<String>,
    pub keys: Option<Rc<Vec<(String, Type)>>>,
}

impl From<Kind> for Type {
    fn from(kind: Kind) -> Self {
        Self {
            objects: Objects::None,
            kind,
            class: None,
            element: None,
            options: StubOptions::default(),
            closures: vec![],
            nullable: false,
            classes: vec![],
            keys: None,
        }
    }
}

impl Type {
    pub fn of_class(kind: Kind, class: impl Into<String>) -> Self {
        let class = class.into();
        let objects = if kind == Kind::Object { Objects::One(class.clone()) } else { Objects::None };
        Self { objects, class: Some(class), ..kind.into() }
    }

    pub fn containing(kind: Kind, element: Option<Self>) -> Self {
        Self { element: element.map(Rc::new), ..kind.into() }
    }

    pub fn opaque(class: impl Into<String>) -> Self {
        Self::of_class(Kind::Opaque, class)
    }

    pub fn promise(element: impl Into<Self>) -> Self {
        Self::containing(Kind::Promise, Some(element.into()))
    }

    pub fn list(element: Option<Self>) -> Self {
        let objects = match element.as_ref().map(|item| &item.objects) {
            None | Some(Objects::None) => Objects::None,
            Some(Objects::Unknown) => Objects::Unknown,
            Some(item) => Objects::Each(Rc::new(item.clone())),
        };
        Self { objects, ..Self::containing(Kind::Array, element) }
    }

    pub fn or_null(self) -> Self {
        Self { nullable: true, ..self }
    }

    pub fn closure(&self) -> Option<&Rc<Environment>> {
        match &self.closures[..] {
            [closure] => Some(closure),
            _ => None,
        }
    }

    pub fn is(&self, kinds: &[Kind]) -> bool {
        kinds.contains(&self.kind)
    }

    pub fn is_static(&self) -> bool {
        self.is(&[Kind::Activity, Kind::Nexus, Kind::ContinueAsNew, Kind::Logger])
    }

    pub fn unknown(declared: &Self) -> Self {
        let class = declared.class.clone().unwrap_or_else(|| declared.kind.to_string());

        Self { nullable: declared.nullable, ..Self::opaque(class) }
    }

    pub fn is_untyped(&self) -> bool {
        self.kind == Kind::Opaque && self.class.as_deref() == Some(UNTYPED)
    }

    pub fn is_opaque(&self) -> bool {
        self.kind == Kind::Opaque || self.kind == Kind::Array && self.element.as_ref().is_some_and(|element| element.is_opaque())
    }

    fn is_plain(&self) -> bool {
        match (self.kind, &self.element, self.class.as_deref()) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null, ..) => true,
            (Kind::Array, Some(element), _) => element.is_plain(),
            (Kind::Opaque, _, Some(class)) => class != UNTYPED && VALUES.contains(&class),
            _ => false,
        }
    }

    fn is_as_known_as(&self, other: &Self) -> bool {
        let is_same_element = match (&self.element, &other.element) {
            (Some(left), Some(right)) => left.is_as_known_as(right),
            (left, right) => left.is_none() && right.is_none(),
        };

        is_same_element && (self.kind, &self.class, self.nullable) == (other.kind, &other.class, other.nullable)
    }

    pub fn without_keys(self) -> Self {
        Self { keys: None, ..self }
    }

    fn key(&self, key: &str) -> Option<Self> {
        self.keys.as_ref()?.iter().rfind(|(name, _)| name == key).map(|(_, kind)| kind.clone())
    }

    pub fn element_or_mixed(&self) -> Self {
        match &self.element {
            Some(element) => (**element).clone(),
            None if self.kind == Kind::Opaque => Kind::Opaque.into(),
            None => Kind::Mixed.into(),
        }
    }

    pub fn at_key(&self, key: Option<&Expr>, position: usize) -> Self {
        let literal = match key.map(|key| &key.node) {
            None => Some(position.to_string()),
            Some(key) => literal_key(key),
        };
        if let Some(known) = literal.and_then(|key| self.key(&key)) {
            return known;
        }
        let element = self.element_or_mixed();
        let has_null = element.is(&[Kind::Null, Kind::Mixed, Kind::Never, Kind::Opaque]);

        if has_null { element } else { element.or_null() }
    }

    pub fn join(self, other: Self) -> Self {
        let arrays = self.kind == Kind::Array && other.kind == Kind::Array;
        let objects = if self.objects == other.objects || arrays && other.element.is_none() {
            self.objects.clone()
        } else if arrays && self.element.is_none() {
            other.objects.clone()
        } else {
            Objects::Unknown
        };
        match (self.kind, other.kind) {
            (Kind::Never, _) => return other,
            (_, Kind::Never) | (Kind::Null, Kind::Null) => return self,
            (Kind::Null, _) => return other.or_null(),
            (_, Kind::Null) => return self.or_null(),
            (Kind::Opaque, Kind::Opaque) if self.class == other.class => return Self { objects, ..self },
            (Kind::Opaque, kind) | (kind, Kind::Opaque) => {
                let class = if self.kind == Kind::Opaque { &self.class } else { &other.class };
                let is_same = class.as_deref() == Some(kind.to_string().as_str());
                let nullable = self.nullable || other.nullable;
                return Self { objects, nullable, ..if is_same { Type::opaque(kind.to_string()) } else { Kind::Opaque.into() } };
            }
            (left, right) if left != right && (self.is_opaque() || other.is_opaque()) => {
                return Self { objects, nullable: self.nullable || other.nullable, ..Kind::Opaque.into() };
            }
            (left, right) if left != right => {
                let kind = if self.is(&HANDLES) || other.is(&HANDLES) { Kind::Ambiguous } else { Kind::Mixed };
                let known = |kind: &Self| kind.kind == Kind::Promise || kind.kind == Kind::Object && kind.class.is_some() || !kind.classes.is_empty();
                let classes = if known(&self) && known(&other) { object_classes(&[&self, &other]) } else { vec![] };
                return Self { objects, classes, ..kind.into() };
            }
            _ => {}
        }
        let element = match (&self.element, &other.element) {
            (Some(left), Some(right)) => Some(Rc::new((**left).clone().join((**right).clone()))),
            (left, right) => left.clone().or_else(|| right.clone()),
        };
        let mut closures: Vec<Rc<Environment>> = vec![];
        if !self.closures.is_empty() && !other.closures.is_empty() {
            for closure in self.closures.iter().chain(&other.closures) {
                if !closures.iter().any(|known| Rc::ptr_eq(&known.function, &closure.function)) {
                    closures.push(closure.clone());
                }
            }
        }
        let keys = match (&self.keys, &other.keys) {
            (Some(left), Some(right)) if left.len() == right.len() && left.iter().all(|(name, _)| other.key(name).is_some()) => Some(Rc::new(
                left.iter().map(|(name, kind)| (name.clone(), kind.clone().join(other.key(name).unwrap_or_else(|| Kind::Never.into())))).collect(),
            )),
            _ => None,
        };
        let mut classes = object_classes(&[&self, &other]);
        if self.kind != Kind::Object || classes.len() < 2 {
            classes.clear();
        }

        Self {
            objects,
            kind: self.kind,
            class: self.class.filter(|class| Some(class) == other.class.as_ref()),
            element,
            options: StubOptions {
                id: same(self.options.id, other.options.id),
                endpoint: same(self.options.endpoint, other.options.endpoint),
                service: same(self.options.service, other.options.service),
                cancellation: if self.options.cancellation == other.options.cancellation { self.options.cancellation } else { Some(MIXED_CANCELLATION) },
                mixes_attempts: self.options.mixes_attempts
                    || other.options.mixes_attempts
                    || (self.options.attempts, self.options.unknown_attempts) != (other.options.attempts, other.options.unknown_attempts),
                workflow: self.options.workflow.clone().filter(|workflow| Some(workflow) == other.options.workflow.as_ref()),
                mixes_local: self.options.mixes_local || other.options.mixes_local || self.options.local != other.options.local,
                ..self.options
            },
            closures,
            nullable: self.nullable || other.nullable,
            classes,
            keys,
        }
    }
}

pub struct Environment {
    pub class: String,
    pub scope: String,
    pub function: Rc<Function>,
    pub parameters: HashMap<String, Type>,
    pub parent: Option<Rc<Environment>>,
    resolved: RefCell<HashMap<String, Type>>,
    children: RefCell<HashMap<*const Function, Rc<Environment>>>,
}

impl Environment {
    pub fn new(class: &str, scope: String, function: Rc<Function>, parameters: HashMap<String, Type>, parent: Option<Rc<Self>>) -> Rc<Self> {
        Rc::new(Self { class: class.into(), scope, function, parameters, parent, resolved: RefCell::default(), children: RefCell::default() })
    }

    pub fn constant_scope(&self, expression: &Expr) -> &str {
        match &expression.node {
            Node::ClassConstant { class, .. } if class == "static" => &self.class,
            _ => &self.scope,
        }
    }

    pub fn child(self: &Rc<Self>, function: &Rc<Function>) -> Rc<Self> {
        let child = || Self::new(&self.class, self.scope.clone(), function.clone(), HashMap::new(), Some(self.clone()));

        self.children.borrow_mut().entry(Rc::as_ptr(function)).or_insert_with(child).clone()
    }
}

#[derive(Clone, Copy)]
enum Target<'a> {
    Variable(&'a str),
    Property(&'a str),
}

impl Target<'_> {
    fn matches(self, expression: &Expr) -> bool {
        match (self, &expression.node) {
            (Self::Variable(name), Node::Variable(other)) => name == other,
            (Self::Property(name), Node::Property { owner, name: other, .. }) => {
                name == other && matches!(&owner.node, Node::Variable(owner) if owner == "this")
            }
            _ => false,
        }
    }
}

pub struct Types<'a> {
    pub project: &'a Project,
    pub hidden_object: Cell<bool>,
    pub unvalued: RefCell<HashSet<String>>,
    pub untyped: RefCell<HashSet<String>>,
    unknown: RefCell<HashMap<String, Type>>,
    found_unknown: Cell<bool>,
    options: &'a ModelOptions,
    active: RefCell<HashSet<String>>,
    properties: RefCell<HashMap<String, Type>>,
}

pub fn is_unknown_array(kind: &Type) -> bool {
    kind.kind == Kind::Opaque && kind.class.as_deref() == Some("array")
}

fn literal_key(key: &Node) -> Option<String> {
    match key {
        Node::String(key) => Some(key.clone()),
        Node::Int(key) => Some(key.to_string()),
        _ => None,
    }
}

fn property_key(scope: &str, name: &str) -> String {
    format!("property {scope}::{name}")
}

fn parameter_key(function: &Function, parameter: &Parameter) -> String {
    format!("parameter {:p}${}", std::ptr::from_ref(function), parameter.name)
}

fn object_classes(kinds: &[&Type]) -> Vec<String> {
    let mut classes: Vec<String> =
        kinds.iter().filter(|kind| kind.kind != Kind::Promise).flat_map(|kind| kind.class.iter().chain(&kind.classes).cloned()).collect();
    classes.sort();
    classes.dedup();

    classes
}

pub fn argument<'a>(arguments: &'a [Argument], position: usize, name: &str) -> Option<&'a Expr> {
    arguments
        .iter()
        .enumerate()
        .find(|(index, argument)| match &argument.name {
            Some(other) => other == name,
            None => *index == position,
        })
        .map(|(_, argument)| &argument.value)
}

pub enum Misbinding {
    Repeated(String),
    Overwrites(String, At),
    Unknown(String, At),
    Refused(At, &'static str),
}

pub fn bind(parameters: &[Parameter], arguments: &[Argument]) -> std::result::Result<Vec<Option<usize>>, Misbinding> {
    let positional = arguments.iter().take_while(|argument| argument.name.is_none()).count();
    let mut bound: Vec<Option<usize>> =
        parameters.iter().enumerate().map(|(index, parameter)| (index < positional && !parameter.variadic).then_some(index)).collect();
    let mut named = HashSet::new();
    for (offset, argument) in arguments[positional..].iter().enumerate() {
        let at = argument.value.at.clone();
        let Some(name) = &argument.name else { return Err(Misbinding::Refused(at, "positional argument after a named argument in argument unpacking")) };
        if !named.insert(name) {
            return Err(Misbinding::Repeated(name.clone()));
        }
        if parameters.iter().any(|parameter| parameter.variadic) {
            return Err(Misbinding::Refused(at, "named argument of a call with a variadic parameter"));
        }
        if arguments[..positional].iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return Err(Misbinding::Refused(at, "named argument after argument unpacking"));
        }
        match parameters.iter().position(|parameter| parameter.name == *name) {
            None => return Err(Misbinding::Unknown(name.clone(), at)),
            Some(index) if bound[index].is_some() => return Err(Misbinding::Overwrites(name.clone(), at)),
            Some(index) => bound[index] = Some(positional + offset),
        }
    }

    Ok(bound)
}

fn call_key(class: &str, method: &Rc<Function>) -> String {
    format!("call {:p} {class}", Rc::as_ptr(method))
}

impl<'a> Types<'a> {
    pub fn new(project: &'a Project, options: &'a ModelOptions) -> Self {
        Self {
            project,
            options,
            hidden_object: Cell::new(false),
            unvalued: RefCell::default(),
            untyped: RefCell::default(),
            unknown: RefCell::default(),
            found_unknown: Cell::new(false),
            active: RefCell::default(),
            properties: RefCell::default(),
        }
    }

    pub fn of(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let at = &expression.at;
        let of = |expression: &Expr| self.of(expression, environment);
        let operation = |kind: Kind, operands: &[&Expr]| self.operation(kind, operands, environment);

        Ok(match &expression.node {
            Node::Int(_) => Kind::Int.into(),
            Node::String(_) => Kind::String.into(),
            Node::Interpolated(_) => operation(Kind::String, &expression.children())?,
            Node::Bool(_) | Node::InstanceOf(..) => Kind::Bool.into(),
            Node::Null => Kind::Null.into(),
            Node::StaticProperty { class, name } => constant_type(self.static_property(at, class, name, environment))?,
            Node::ClassConstant { class, name } => {
                let owner = if ["self", "static"].contains(&class.as_str()) { environment.constant_scope(expression) } else { class };
                if self.project.is_case(owner, name)? {
                    Type::of_class(Kind::Enum, owner)
                } else {
                    constant_type(self.project.evaluate(expression, environment.constant_scope(expression)))?
                }
            }
            Node::ClassOf(_) => Type::opaque("string"),
            Node::Clone(value) => {
                let kind = of(value)?;
                match &kind.class {
                    Some(class) if !kind.nullable && kind.kind == Kind::Object && self.project.method(class, "__clone")?.is_none() => Type::opaque(class),
                    _ => return Err(Error::at(at, "Unsupported expression")),
                }
            }
            Node::Array(items) if items.is_empty() => Type::list(None),
            Node::Array(items) if self.has_unknown_key(items.iter().flatten().filter_map(|item| item.key.as_ref()), environment)? => Type::opaque("array"),
            Node::Array(items) => {
                let element = self.join_all(items.iter().flatten().map(|item| &item.value), environment)?;
                let mut is_data = element.kind == Kind::Opaque && element.class.is_none();
                for item in items.iter().flatten() {
                    is_data = is_data && self.is_value(&self.of(&item.value, environment)?)?;
                }
                let mixed_objects = element.objects == Objects::Unknown;
                let mut array = Type::list(Some(if is_data { Type::opaque("mixed") } else { element }));
                let mut keys = vec![];
                for (position, item) in items.iter().flatten().enumerate() {
                    if let Some(key) = item.key.as_ref().map_or_else(|| Some(position.to_string()), |key| literal_key(&key.node)) {
                        keys.push((key, self.of(&item.value, environment)?));
                    }
                }
                if keys.len() == items.len() {
                    array.keys = Some(Rc::new(keys));
                }
                if mixed_objects {
                    let mut fields = indexmap::IndexMap::new();
                    for (index, item) in items.iter().flatten().enumerate() {
                        let key = match item.key.as_ref().map(|key| &key.node) {
                            None => index.to_string(),
                            Some(Node::String(key)) => key.clone(),
                            Some(Node::Int(key)) => key.to_string(),
                            _ => return Ok(Type { objects: Objects::Unknown, ..array }),
                        };
                        fields.insert(key, self.of(&item.value, environment)?.objects);
                    }
                    fields.retain(|_, objects| *objects != Objects::None);
                    array.objects = Objects::Keys(Rc::new(fields.into_iter().collect()));
                }
                array
            }
            Node::Variable(name) => self.variable(name, environment)?,
            Node::Assign(_, value) => of(value)?,
            Node::Compound(Operator::Coalesce, left, right) => of(left)?.join(of(right)?),
            Node::Compound(Operator::Concat, left, right) => operation(Kind::String, &[left, right])?,
            Node::Compound(_, left, right) => operation(Kind::Int, &[left, right])?,
            Node::Increment { target, .. } => operation(Kind::Int, &[target])?,
            Node::Property { owner, nullsafe: true, .. } if of(owner)?.kind == Kind::Null => Kind::Null.into(),
            Node::Property { owner, name, nullsafe } => {
                let kind = self.fetch(at, owner, name, environment)?;
                Type { nullable: kind.nullable || *nullsafe, ..kind }
            }
            Node::Index { array, key } => {
                let array = of(array)?;
                match array.is_opaque() || self.has_unknown_key(key.as_deref().into_iter(), environment)? {
                    true => Kind::Opaque.into(),
                    false => array.at_key(key.as_deref(), usize::MAX),
                }
            }
            Node::Yield(None) => Kind::Null.into(),
            Node::Yield(Some(value)) => yielded(of(value)?),
            Node::YieldFrom(value) => of(value)?.element_or_mixed(),
            Node::Binary(Operator::Coalesce, left, right) => {
                let (left, right) = (of(left)?, of(right)?);
                if left.kind == Kind::Null { right } else { Type { nullable: false, ..left }.join(right) }
            }
            Node::Binary(Operator::Concat, left, right) => operation(Kind::String, &[left, right])?,
            Node::Binary(Operator::Add | Operator::Subtract | Operator::Multiply, left, right) => operation(Kind::Int, &[left, right])?,
            Node::Binary(Operator::And, left, _) if self.absent_test(left, environment)? == Some(false) => Kind::Bool.into(),
            Node::Binary(_, left, right) => operation(Kind::Bool, &[left, right])?,
            Node::Negate(value) | Node::Cast(crate::ast::Cast::Int, value) => operation(Kind::Int, &[value])?,
            Node::Not(value) | Node::Empty(value) | Node::Cast(crate::ast::Cast::Bool, value) => operation(Kind::Bool, &[value])?,
            Node::Cast(crate::ast::Cast::String, value) => operation(Kind::String, &[value])?,
            Node::Isset(values) => operation(Kind::Bool, &values.iter().collect::<Vec<_>>())?,
            Node::Ternary { condition, then, otherwise } => match self.absent_test(condition, environment)? {
                Some(true) => of(then)?,
                Some(false) => of(otherwise)?,
                None => of(then)?.join(of(otherwise)?),
            },
            Node::Match { subject, arms, default } => {
                let mut live = vec![];
                for arm in arms {
                    if !matches!(subject.node, Node::Bool(true)) || !self.is_dead(&arm.conditions, environment)? {
                        live.push(&arm.body);
                    }
                }
                self.join_all(live.into_iter().chain(default.as_deref()), environment)?
            }
            Node::Throw(_) => Kind::Never.into(),
            Node::Closure(function) => Type { closures: vec![environment.child(function)], ..Kind::Closure.into() },
            Node::New { class, .. } => self.created(at, class, environment)?,
            Node::Method { owner, name, arguments } => self.method(at, owner, name, arguments, environment)?,
            Node::MethodReference { owner, name } => {
                let owner = of(owner)?;
                let Some(class) = owner.class.as_ref().filter(|_| owner.kind == Kind::Object) else {
                    return Err(Error::at(at, format!("Unsupported callable of the type {}", owner.kind)));
                };
                let method = self.project.method_at(at, class, name)?;
                Type { closures: vec![Environment::new(class, self.project.scope(class, &method)?, method, HashMap::new(), None)], ..Kind::Closure.into() }
            }
            Node::StaticMethod { class, name, arguments } => self.static_method(at, class, name, arguments, environment)?,
            Node::Function { name, fallback, arguments } => self.function(&self.project.function(at, name, fallback.as_deref())?, arguments, environment)?,
            Node::Invoke { callee, arguments } => {
                let callee = of(callee)?;
                if let (Kind::Object, Some(class)) = (callee.kind, &callee.class) {
                    return self.user_method(at, class, "__invoke", arguments, environment);
                }
                if callee.kind != Kind::Closure || callee.closures.is_empty() {
                    return Err(Error::at(at, "The called closure is not known"));
                }
                let generators = callee.closures.iter().filter(|closure| closure.function.is_generator()).count();
                if generators != 0 && generators != callee.closures.len() {
                    return Err(Error::at(at, "Unsupported call of closures of which only some are generators"));
                }
                let mut returned = Type::from(Kind::Never);
                for closure in &callee.closures {
                    returned = returned.join(self.returned(closure)?);
                }
                if generators != 0 { Type::containing(Kind::Generator, Some(returned)) } else { returned }
            }
            Node::Unsupported(reason) => return Err(Error::at(at, format!("Unsupported {reason}"))),
            Node::Unpack(_) => return Err(Error::at(at, "Unsupported argument unpacking")),
        })
    }

    pub fn named(&self, name: &str) -> Result<Type> {
        Ok(match name {
            "int" => Kind::Int.into(),
            "float" => Type::of_class(Kind::Mixed, "float"),
            "string" => Kind::String.into(),
            "bool" => Kind::Bool.into(),
            "true" | "false" => Type::of_class(Kind::Bool, name),
            "void" | "null" => Kind::Null.into(),
            "array" | "iterable" => Type::list(None),
            "callable" | "Closure" => Kind::Closure.into(),
            ACTIVITY_PROXY | CHILD_PROXY | NEXUS_PROXY | NEXUS_HANDLE => Kind::Mixed.into(),
            _ if self.project.is_a(name, LOGGER)? && !self.project.is_own(name) => Kind::Logger.into(),
            _ if self.project.is_throwable(name)? => Type::of_class(Kind::Throwable, name),
            _ if self.project.is_a(name, SCOPE)? => Kind::Scope.into(),
            _ => match self.project.find(name)?.map(|class| class.kind) {
                Some(ClassKind::Enum) => Type::of_class(Kind::Enum, name),
                Some(ClassKind::Class) => Type::of_class(Kind::Object, name),
                _ => Kind::Mixed.into(),
            },
        })
    }

    pub fn declared(&self, hint: Option<&Hint>) -> Result<Type> {
        match hint {
            Some(Hint::Name(name)) => self.named(name),
            Some(Hint::Nullable(hint)) => {
                let result = self.declared(Some(hint))?;
                Ok(if result.is(&[Kind::Null, Kind::Mixed]) { result } else { result.or_null() })
            }
            _ => Ok(Kind::Mixed.into()),
        }
    }

    pub fn variable(&self, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        if name == "this" {
            return Ok(Type::of_class(Kind::Object, &environment.class));
        }
        if let Some(parent) = &environment.parent
            && environment.function.uses.iter().any(|item| item.name == name && item.by_reference)
        {
            return self.variable(name, parent);
        }
        if let Some(resolved) = environment.resolved.borrow().get(name) {
            return Ok(resolved.clone());
        }
        let (result, is_final) = self.guarded(format!("{:p}${name}", Rc::as_ptr(environment)), || self.infer(name, environment))?;
        if is_final {
            environment.resolved.borrow_mut().insert(name.into(), result.clone());
        }

        Ok(result)
    }

    pub fn property(&self, class: &str, name: &str) -> Result<Type> {
        let Some(property) = self.project.property(class, name)? else {
            if self.project.method(class, "__get")?.is_some() {
                let reason = format!("The property {class}::${name} has no declaration, and {class}::__get() gives its value");
                return Err(Error::Project(format!("{reason}. {}", Action::Run.text())));
            }
            return Err(Error::Project(format!("The property {class}::${name} does not exist.")));
        };
        if property.is_hooked {
            return Err(Error::at(&property.at, "Unsupported property hook"));
        }
        let declared = match property.hint.as_ref() {
            Some(Hint::Name(name)) if name == "self" => Type::of_class(Kind::Object, class),
            Some(Hint::Nullable(hint)) if matches!(hint.as_ref(), Hint::Name(name) if name == "self") => Type::of_class(Kind::Object, class).or_null(),
            hint => self.declared(hint)?,
        };
        let unknown = self.unknown.borrow().get(&property_key(&property.scope, name)).cloned();
        if declared.is(&[Kind::Object, Kind::Throwable, Kind::Logger, Kind::Scope, Kind::Enum]) {
            return Ok(unknown.unwrap_or(declared));
        }
        let key = format!("{class}::{name}");
        if let Some(resolved) = self.properties.borrow().get(&key) {
            return Ok(resolved.clone());
        }
        let (result, is_final) = self.guarded(key.clone(), || {
            let mut result = if declared.kind == Kind::Array { declared.clone() } else { Kind::Never.into() };
            if let Some(unknown) = unknown {
                result = result.join(unknown);
            }
            if let Some(default) = &property.default {
                result = result.join(constant_type(self.project.evaluate(default, &property.scope))?);
            }
            let methods = self.project.methods(class)?;
            for method in methods.iter().filter(|method| is_called(method, &methods)) {
                let environment = Environment::new(class, self.project.scope(class, method)?, method.clone(), HashMap::new(), None);
                result = result.join(self.assigned(&method.body, &environment, Target::Property(name))?);
            }

            let documented = property.doc.as_ref().map(|doc| self.stub(doc, &HashMap::new())).transpose()?.flatten();
            Ok(match result.kind {
                _ if result.is_opaque() => documented.unwrap_or(result),
                _ if declared.is(&[Kind::Int, Kind::String, Kind::Bool]) => declared.clone(),
                Kind::Never => documented.unwrap_or_else(|| Kind::Mixed.into()),
                _ => result,
            })
        })?;
        if is_final {
            self.properties.borrow_mut().insert(key, result.clone());
        }

        Ok(result)
    }

    pub fn returned(&self, environment: &Rc<Environment>) -> Result<Type> {
        let (result, _) = self.guarded(format!("return {:p}", Rc::as_ptr(environment)), || {
            let mut result = Type::from(Kind::Never);
            for statement in self.live(&environment.function.body, environment)? {
                if let StatementKind::Return(value) = &statement.kind {
                    let returned = value.as_ref().map_or_else(|| Ok(Kind::Null.into()), |value| self.of(value, environment))?;
                    result = result.join(returned);
                }
            }
            let is_arrow = environment.function.shape == Shape::Arrow;

            Ok(if result.kind == Kind::Never && !is_arrow { Kind::Null.into() } else { result })
        })?;

        Ok(result)
    }

    pub fn call(&self, class: &str, method: &Rc<Function>, arguments: &[Argument], caller: &Rc<Environment>) -> Result<Rc<Environment>> {
        let is_recursive = self.active.borrow().contains(&call_key(class, method));
        let bound = bind(&method.parameters, arguments).unwrap_or_default();
        let mut parameters = HashMap::new();
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.declared(parameter.hint.as_ref())?;
            if parameter.variadic {
                let mut passed = vec![];
                for value in arguments.iter().skip(position).filter(|argument| argument.name.is_none()).map(|argument| &argument.value) {
                    let kind = if is_recursive { declared.clone() } else { self.of(value, caller)? };
                    check_type(&declared, &kind, &value.at)?;
                    passed.push(kind);
                }
                parameters.insert(parameter.name.clone(), variadic(declared, passed));
                continue;
            }
            if let Some(value) = bound.get(position).copied().flatten().map(|index| &arguments[index].value) {
                let passed = if is_recursive { declared.clone() } else { self.of(value, caller)? };
                check_type(&declared, &passed, &value.at)?;
                let is_refined = declared.is(&[Kind::Mixed, Kind::Array, Kind::Promise, Kind::Closure]) || passed.is_opaque();
                let class = if is_recursive || passed.kind != Kind::String { None } else { self.class_text(value, caller).ok() };
                let kind = match class {
                    Some(class) => Type::of_class(Kind::String, class),
                    None if is_refined => passed,
                    None => declared,
                };
                parameters.insert(parameter.name.clone(), kind);
            }
        }

        Ok(Environment::new(class, self.project.scope(class, method)?, method.clone(), parameters, None))
    }

    fn guarded(&self, key: String, resolve: impl FnOnce() -> Result<Type>) -> Result<(Type, bool)> {
        if !self.active.borrow_mut().insert(key.clone()) {
            return Ok((Kind::Never.into(), false));
        }
        let result = resolve();
        self.active.borrow_mut().remove(&key);

        Ok((result?, self.active.borrow().is_empty()))
    }

    fn infer(&self, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        let function = &environment.function;
        let mut result = Type::from(Kind::Never);
        if let Some((position, parameter)) = function.parameters.iter().enumerate().find(|(_, parameter)| parameter.name == name) {
            result = match environment.parameters.get(name) {
                Some(result) => result.clone(),
                None => self.passed(parameter, position, environment)?,
            };
        }
        if let Some(parent) = &environment.parent
            && result.kind == Kind::Never
            && (function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name))
        {
            result = self.variable(name, parent)?;
        }
        let assigned = self.assigned(&function.body, environment, Target::Variable(name))?;
        if result.kind == Kind::Mixed && assigned.kind != Kind::Never && function.parameters.is_empty() {
            return Ok(assigned);
        }

        Ok(result.join(assigned))
    }

    fn passed(&self, parameter: &Parameter, position: usize, environment: &Rc<Environment>) -> Result<Type> {
        let function = &environment.function;
        if let Some(unknown) = self.unknown.borrow().get(&parameter_key(function, parameter)) {
            return Ok(unknown.clone());
        }
        let declared = self.parameter(parameter)?;
        if declared.kind != Kind::Closure || parameter.variadic || function.is_public || function.shape != Shape::Method {
            return Ok(declared);
        }
        let class = &environment.class;
        let key = format!("passed {class}::{}${}", function.name, parameter.name);
        let (result, _) = self.guarded(key, || {
            let mut result = Type::from(Kind::Never);
            for method in self.project.methods(class)? {
                let caller = Environment::new(class, self.project.scope(class, &method)?, method.clone(), HashMap::new(), None);
                result = result.join(self.passed_in(&method.body, &caller, function, parameter, position)?);
            }
            Ok(if result.closures.is_empty() { declared.clone() } else { result })
        })?;

        Ok(if result.kind == Kind::Never { declared } else { result })
    }

    fn passed_in(&self, body: &[Statement], caller: &Rc<Environment>, function: &Function, parameter: &Parameter, position: usize) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for statement in statements(body) {
            for expression in expressions(statement) {
                let (name, arguments) = match &expression.node {
                    Node::Closure(inner) => {
                        result = result.join(self.passed_in(&inner.body, &caller.child(inner), function, parameter, position)?);
                        continue;
                    }
                    Node::MethodReference { name, .. } if name.eq_ignore_ascii_case(&function.name) => return Ok(Kind::Closure.into()),
                    Node::Method { owner, name, arguments } if matches!(&owner.node, Node::Variable(this) if this == "this") => (name, arguments),
                    Node::StaticMethod { class, name, arguments } if matches!(class.as_str(), "self" | "static") => (name, arguments),
                    _ => continue,
                };
                if !name.eq_ignore_ascii_case(&function.name) {
                    continue;
                }
                result = match argument(arguments, position, &parameter.name) {
                    Some(value) => result.join(self.of(value, caller)?),
                    None => result.join(Kind::Closure.into()),
                };
            }
        }

        Ok(result)
    }

    fn parameter(&self, parameter: &Parameter) -> Result<Type> {
        let declared = self.declared(parameter.hint.as_ref())?;

        Ok(if parameter.variadic { Type::list(Some(declared)) } else { declared })
    }

    pub fn forget(&self) -> bool {
        self.properties.borrow_mut().clear();
        self.unvalued.borrow_mut().clear();
        self.hidden_object.set(false);

        self.found_unknown.replace(false)
    }

    pub fn learn_parameter(&self, function: &Function, parameter: &Parameter, passed: Type) -> Result<()> {
        self.learn(parameter_key(function, parameter), self.parameter(parameter)?, passed);

        Ok(())
    }

    pub fn learn_property(&self, property: &crate::ast::Property, passed: Type) -> Result<()> {
        self.learn(property_key(&property.scope, &property.name), self.declared(property.hint.as_ref())?, passed);

        Ok(())
    }

    pub fn learn_message(&self, class: &str) {
        self.learn(format!("{MESSAGE_OF}{class}"), Kind::String.into(), Type::opaque("string"));
    }

    fn has_unknown_message(&self, caught: &str) -> Result<bool> {
        for place in self.unknown.borrow().keys() {
            if let Some(class) = place.strip_prefix(MESSAGE_OF)
                && self.project.is_a(class, caught)?
            {
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn learn(&self, place: String, declared: Type, passed: Type) {
        if !passed.is_opaque() {
            return;
        }
        let kind = if declared.is(&[Kind::Mixed, Kind::Array]) { passed.without_keys() } else { Type::unknown(&declared) };
        let known = self.unknown.borrow().get(&place).cloned();
        let kind = known.iter().cloned().fold(kind, Type::join);
        if !known.is_some_and(|known| known.is_as_known_as(&kind)) {
            self.unknown.borrow_mut().insert(place, kind);
            self.found_unknown.set(true);
        }
    }

    fn assigned(&self, body: &[Statement], environment: &Rc<Environment>, target: Target) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for statement in self.live(body, environment)? {
            match &statement.kind {
                StatementKind::Foreach { array, key, value, .. } => {
                    if key.as_ref().is_some_and(|key| target.matches(key)) {
                        result = result.join(Kind::Mixed.into());
                    }
                    result = result.join(self.stored(value, target, environment, &|| {
                        let array = self.of(array, environment)?;
                        Ok(match array.kind {
                            _ if array.is_opaque() => Kind::Opaque.into(),
                            Kind::Never => array,
                            Kind::Array if array.element.is_none() => Kind::Never.into(),
                            _ => array.element_or_mixed(),
                        })
                    })?);
                }
                StatementKind::Unset(values) => result = result.join(self.shortened(values.iter(), target)?),
                StatementKind::Try { catches, .. } => {
                    for catch in catches {
                        if matches!(target, Target::Variable(name) if catch.variable.as_deref() == Some(name)) {
                            let class = catch.classes.first().filter(|_| catch.classes.len() == 1).cloned();
                            result = result.join(Type { class, ..Kind::Throwable.into() });
                        }
                    }
                }
                _ => {}
            }
            for expression in expressions(statement) {
                result = result.join(self.assigned_in(expression, environment, target)?);
            }
        }

        Ok(result)
    }

    fn assigned_in(&self, expression: &Expr, environment: &Rc<Environment>, target: Target) -> Result<Type> {
        match &expression.node {
            Node::Closure(function) => {
                let shares = |name: &str| function.uses.iter().any(|item| item.name == name && item.by_reference);
                match target {
                    Target::Variable(name) if !shares(name) => Ok(Kind::Never.into()),
                    _ => self.assigned(&function.body, &environment.child(function), target),
                }
            }
            Node::Assign(left, right) => self.stored(left, target, environment, &|| self.of(right, environment)),
            Node::Compound(_, left, _) | Node::Increment { target: left, .. } => self.stored(left, target, environment, &|| self.of(expression, environment)),
            node if is_write(node) => match node {
                Node::Function { arguments, .. } => self.shortened(arguments.iter().map(|argument| &argument.value), target),
                _ => Ok(Kind::Never.into()),
            },
            _ => Ok(Kind::Never.into()),
        }
    }

    fn shortened<'b>(&self, mut arrays: impl Iterator<Item = &'b Expr>, target: Target) -> Result<Type> {
        Ok(if arrays.any(|array| target.matches(base(array))) { Type::list(None) } else { Kind::Never.into() })
    }

    fn has_unknown_key<'b>(&self, keys: impl Iterator<Item = &'b Expr>, environment: &Rc<Environment>) -> Result<bool> {
        for key in keys {
            if self.of(key, environment)?.is_opaque() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn stored(&self, left: &Expr, target: Target, environment: &Rc<Environment>, value: &dyn Fn() -> Result<Type>) -> Result<Type> {
        if target.matches(left) {
            return value();
        }

        Ok(match &left.node {
            Node::Index { array, key } => {
                let element = self.stored(array, target, environment, value)?;
                match element.kind {
                    Kind::Never => element,
                    _ if is_unknown_array(&element) || self.has_unknown_key(key.as_deref().into_iter(), environment)? => Type::opaque("array"),
                    _ => Type::list(Some(element)),
                }
            }
            Node::Array(items) => {
                let mut result = Type::from(Kind::Never);
                for (position, item) in items.iter().enumerate().filter_map(|(position, item)| Some((position, item.as_ref()?))) {
                    result = result.join(self.stored(&item.value, target, environment, &|| match self.has_unknown_key(item.key.iter(), environment)? {
                        true => Ok(Kind::Opaque.into()),
                        false => Ok(value()?.at_key(item.key.as_ref(), position)),
                    })?);
                }
                result
            }
            _ => Kind::Never.into(),
        })
    }

    pub fn static_property(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<Value> {
        let owner = match class {
            "self" => environment.scope.clone(),
            "static" => environment.class.clone(),
            "parent" => self.project.parent(&environment.scope)?,
            named => named.to_string(),
        };
        let lineage = self.project.lineage(&owner)?;
        let declared = lineage.iter().find_map(|class| Some((class, class.properties.iter().find(|property| property.is_static && property.name == name)?)));
        let Some((declaring, property)) = declared else {
            return Err(Error::at(at, format!("Unsupported read of the undeclared static property {owner}::${name}")));
        };
        if !self.project.is_own(&declaring.name) {
            return Err(Error::at(at, format!("Unsupported read of the static property {owner}::${name} of a class outside the project")));
        }
        if let Some(write) = self.project.static_write(&declaring.name, name)? {
            let file = write.file.rsplit('/').next().unwrap_or_default();
            return Err(Error::at(at, format!("Unsupported read of the static property {owner}::${name}, which {file}:{} changes", write.line)));
        }
        match (&property.default, &property.hint) {
            (Some(default), _) => self.project.evaluate(default, &declaring.name),
            (None, None) => Ok(Value::Null),
            (None, Some(_)) => Err(Error::at(at, format!("Unsupported read of the typed static property {owner}::${name} without a default value"))),
        }
    }

    pub fn absent_test(&self, condition: &Expr, environment: &Rc<Environment>) -> Result<Option<bool>> {
        match &condition.node {
            Node::Not(inner) => Ok(self.absent_test(inner, environment)?.map(|truth| !truth)),
            Node::InstanceOf(value, class) if matches!(value.node, Node::Variable(_) | Node::Property { .. }) && !self.project.exists(class)? => {
                let kind = self.of(value, environment)?;
                let is_known = kind.is(&[Kind::Throwable, Kind::Object, Kind::Enum, Kind::Int, Kind::String, Kind::Bool, Kind::Array, Kind::Null]);
                for candidate in kind.class.iter().chain(&kind.classes) {
                    if kind.is(&[Kind::Throwable, Kind::Object, Kind::Enum]) && self.project.is_a(candidate, class)? {
                        return Ok(None);
                    }
                }
                Ok(is_known.then_some(false))
            }
            _ => Ok(None),
        }
    }

    fn is_dead(&self, conditions: &[Expr], environment: &Rc<Environment>) -> Result<bool> {
        for condition in conditions {
            if self.absent_test(condition, environment)? != Some(false) {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn decided<'b>(&self, statement: &'b Statement, environment: &Rc<Environment>) -> Result<Option<&'b [Statement]>> {
        let StatementKind::If { clauses, otherwise } = &statement.kind else {
            return Ok(None);
        };
        for (condition, clause) in clauses {
            match self.absent_test(condition, environment)? {
                Some(false) => continue,
                Some(true) => return Ok(Some(clause)),
                None => return Ok(None),
            }
        }

        Ok(Some(otherwise))
    }

    pub fn ends(&self, statement: &Statement, environment: &Rc<Environment>) -> Result<bool> {
        Ok(self.decided(statement, environment)?.is_some_and(|body| !falls_through(body)))
    }

    fn live<'b>(&self, body: &'b [Statement], environment: &Rc<Environment>) -> Result<Vec<&'b Statement>> {
        let mut result = vec![];
        for statement in body {
            result.push(statement);
            if let StatementKind::If { clauses, otherwise } = &statement.kind {
                let mut is_decided = false;
                for (condition, clause) in clauses {
                    match self.absent_test(condition, environment)? {
                        Some(false) => continue,
                        Some(true) => is_decided = true,
                        None => {}
                    }
                    result.extend(self.live(clause, environment)?);
                    if is_decided {
                        break;
                    }
                }
                if !is_decided {
                    result.extend(self.live(otherwise, environment)?);
                }
                if self.ends(statement, environment)? {
                    break;
                }
                continue;
            }
            for inner in statement.bodies() {
                result.extend(self.live(inner, environment)?);
            }
        }

        Ok(result)
    }

    fn join_all<'b>(&self, values: impl Iterator<Item = &'b Expr>, environment: &Rc<Environment>) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for value in values {
            result = result.join(self.of(value, environment)?);
        }

        Ok(result)
    }

    fn operation(&self, kind: Kind, operands: &[&Expr], environment: &Rc<Environment>) -> Result<Type> {
        for operand in operands {
            let operand = self.of(operand, environment)?;
            if operand.is_opaque() || kind == Kind::String && self.has_unknown_text(&operand)? {
                return Ok(Type::opaque(kind.to_string()));
            }
        }

        Ok(kind.into())
    }

    fn fetch(&self, at: &At, owner: &Expr, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        let owner = self.of(owner, environment)?;
        match &owner.class {
            Some(class) if owner.kind == Kind::Opaque && self.is_data(&owner)? => {
                let property = self.project.properties(class)?.into_iter().find(|property| property.name == name);
                Ok(property.map_or_else(|| Kind::Opaque.into(), |property| declared_class(property.hint.as_ref(), class)))
            }
            _ if owner.is_opaque() => Ok(Kind::Opaque.into()),
            Some(_) if owner.kind == Kind::Enum && name == "name" => Ok(Kind::String.into()),
            Some(class) if owner.kind == Kind::Enum && name == "value" => match self.project.cases(class)?.first().and_then(|case| case.get("value")) {
                Some(value) => Ok(of_value(value)),
                None => Err(Error::at(at, format!("The enum {class} has no value"))),
            },
            Some(class) if owner.kind == Kind::Object => self.property(class, name),
            None if owner.kind == Kind::Object && !owner.classes.is_empty() => {
                owner.classes.iter().try_fold(Kind::Never.into(), |result: Type, class| Ok(result.join(self.property(class, name)?)))
            }
            _ if owner.kind == Kind::Promise => Ok(Kind::Opaque.into()),
            _ => Err(Error::at(at, format!("Unsupported property of the type {}", owner.kind))),
        }
    }

    fn created(&self, at: &At, class: &str, environment: &Rc<Environment>) -> Result<Type> {
        match class {
            "self" => Ok(Type::of_class(Kind::Object, &environment.scope)),
            "static" => Ok(Type::of_class(Kind::Object, &environment.class)),
            DEFERRED => Ok(Kind::Deferred.into()),
            _ if TIME_CLASSES.contains(&class) => Ok(Type::opaque(class)),
            _ if is_built_in(class) || self.project.exists(class)? => self.named(class),
            _ if self.project.lacks_the_sdk_for(class)? => {
                Err(Error::refused(at, format!("The project has no Temporal PHP SDK, so the class {class} does not exist"), &INSTALL_SDK))
            }
            _ => Err(Error::refused(at, format!("The class {class} does not exist"), &INSTALL)),
        }
    }

    fn method(&self, at: &At, builder: &Expr, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let owner = self.of(builder, environment)?;
        let unsupported = || Err(Error::at(at, format!("Unsupported method {name}() of the type {}", owner.kind)));

        Ok(match (owner.kind, &owner.class) {
            (Kind::Opaque, Some(class)) if self.is_data(&owner)? => {
                self.built(builder, self.declared_result_class(class, name, arguments, environment)?, environment)?
            }
            _ if owner.is_opaque() => Kind::Opaque.into(),
            (Kind::Logger, _) => Kind::Null.into(),
            (Kind::Never, _) => owner,
            (Kind::Activity, None) => self.declared_result(arguments, 2, environment)?,
            (Kind::Activity, Some(class)) => {
                let (name, method, _) = self.project.activity(at, class, name)?;
                operation(&name, self.refined(&name, method.result.as_ref())?)
            }
            (Kind::ContinueAsNew, _) => Type::promise(Kind::Mixed),
            (Kind::Child, None) => match (name, &owner.options.workflow) {
                ("execute", Some(workflow)) => self.named_result(workflow, arguments, 1, environment)?,
                ("signal", _) => Type::promise(Kind::Null),
                _ => return unsupported(),
            },
            (Kind::Child, Some(class)) => {
                let workflow = self.project.workflow(class)?;
                if workflow.handler == name {
                    operation(&workflow.name, self.refined(&workflow.name, workflow.result.as_ref())?)
                } else {
                    Type::promise(Kind::Null)
                }
            }
            (Kind::Nexus, class) => {
                let (operation_name, result) = match (class, name) {
                    (Some(class), _) => {
                        let (name, result) = self.project.nexus_operation(at, class, name)?;
                        let result = self.refined(&name, result.as_ref())?;
                        (name, result)
                    }
                    (None, "execute" | "start") => {
                        let result = self.declared_result(arguments, 2, environment)?;
                        (result.class.clone().unwrap_or_default(), result.element_or_mixed())
                    }
                    _ => return unsupported(),
                };
                let result = operation(&operation_name, result);
                if class.is_none() && name == "start" { Type::promise(Type { kind: Kind::NexusHandle, ..result }) } else { result }
            }
            (Kind::NexusHandle, _) => match name {
                "getResult" => Type { kind: Kind::Promise, nullable: false, ..owner },
                "getOperationToken" => Type::from(Kind::String).or_null(),
                _ => return unsupported(),
            },
            (Kind::Deferred, _) => {
                if name == "promise" {
                    Type::promise(Kind::Mixed)
                } else {
                    Kind::Null.into()
                }
            }
            (Kind::Promise | Kind::Scope, _) => match name {
                "cancel" => Kind::Null.into(),
                "isCancelled" => Kind::Bool.into(),
                _ => return unsupported(),
            },
            (Kind::Throwable, class) => match name {
                "getPrevious" => Type::from(Kind::Throwable).or_null(),
                "getMessage" => match class.as_deref() {
                    None | Some("Throwable" | "Exception") => Type::opaque("string"),
                    Some(class) if self.project.is_a(class, FAILURE)? || self.has_unknown_message(class)? => Type::opaque("string"),
                    _ => Kind::String.into(),
                },
                "getCode" => Type::opaque("int"),
                "getOriginalMessage" | "getType" => Kind::String.into(),
                "getEndpoint" | "getService" | "getOperation" | "getOperationToken" if class.as_deref() == Some(NEXUS_FAILURE) => Kind::String.into(),
                "getScheduledEventId" if class.as_deref() == Some(NEXUS_FAILURE) => Type::opaque("int"),
                "isNonRetryable" => Kind::Bool.into(),
                "addSuppressed" => Kind::Null.into(),
                _ => return unsupported(),
            },
            _ if self.has_unknown_result(&owner, name)? => Kind::Opaque.into(),
            (Kind::Object, Some(class)) if self.is_setter(class, name)? => owner,
            (Kind::Object, Some(class)) => self.built(builder, self.user_method(at, class, name, arguments, environment)?, environment)?,
            _ => return unsupported(),
        })
    }

    pub fn is_unknown_constant(&self, expression: &Expr, scope: &str) -> bool {
        constant_type(self.project.evaluate(expression, scope)).is_ok_and(|kind| kind.is_opaque())
    }

    fn has_unknown_text(&self, kind: &Type) -> Result<bool> {
        match &kind.class {
            Some(class) if kind.kind == Kind::Object => self.is_passive(class, "__toString", &mut vec![]),
            _ => Ok(false),
        }
    }

    pub fn has_unknown_result(&self, owner: &Type, name: &str) -> Result<bool> {
        let is_of_promise = PROMISE_METHODS.iter().any(|method| method.eq_ignore_ascii_case(name));

        Ok(owner.kind == Kind::Ambiguous && !is_of_promise && self.is_passive_in(&owner.classes, name)?)
    }

    pub fn is_passive_in(&self, classes: &[String], name: &str) -> Result<bool> {
        for class in classes {
            if !self.is_passive(class, name, &mut vec![])? {
                return Ok(false);
            }
        }

        Ok(!classes.is_empty())
    }

    fn is_passive(&self, class: &str, name: &str, seen: &mut Vec<String>) -> Result<bool> {
        if seen.iter().any(|other| other.eq_ignore_ascii_case(name)) {
            return Ok(true);
        }
        seen.push(name.into());
        let Some(method) = self.project.method(class, name)?.filter(|method| !method.is_abstract) else {
            return Ok(false);
        };
        let environment = Environment::new(class, self.project.scope(class, &method)?, method.clone(), HashMap::new(), None);
        let is_local = |target: &Expr| matches!(target.node, Node::Variable(_));
        let is_plain = |value: &Expr| self.of(value, &environment).is_ok_and(|kind| kind.is_plain());
        let is_array = |value: &Expr| self.of(value, &environment).is_ok_and(|kind| kind.kind == Kind::Array);
        let mut called = vec![];
        for statement in statements(&method.body) {
            let is_simple = match &statement.kind {
                StatementKind::Unsupported(_) | StatementKind::Unset(_) => false,
                StatementKind::Foreach { array, value, .. } => is_array(array) && is_local(value),
                StatementKind::Switch { subject, .. } => is_plain(subject),
                _ => true,
            };
            if !is_simple {
                return Ok(false);
            }
            for expression in expressions(statement) {
                let is_passive = match &expression.node {
                    Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(owner) if owner == "this") => {
                        called.push(name.clone());
                        true
                    }
                    Node::Function { name, fallback, arguments } => {
                        let name = fallback.as_deref().unwrap_or(name);
                        is_described_function(name)
                            && arguments.iter().enumerate().all(|(position, argument)| {
                                let is_read = is_plain(&argument.value) || name == "count" && is_array(&argument.value);
                                is_read && (!is_reference_parameter(name, position) || is_local(&argument.value))
                            })
                    }
                    Node::Assign(target, _) | Node::Increment { target, .. } => is_local(target),
                    Node::Compound(_, target, value) => is_local(target) && is_plain(target) && is_plain(value),
                    Node::Binary(Operator::And | Operator::Or | Operator::Coalesce | Operator::Identical | Operator::NotIdentical, ..) => true,
                    Node::Binary(_, left, right) => is_plain(left) && is_plain(right),
                    Node::Interpolated(_) | Node::Cast(..) => expression.children().into_iter().all(is_plain),
                    Node::Index { array, .. } => is_array(array),
                    Node::Property { .. } => self.of(expression, &environment).is_ok(),
                    Node::Null
                    | Node::Bool(_)
                    | Node::Int(_)
                    | Node::String(_)
                    | Node::Array(_)
                    | Node::Variable(_)
                    | Node::ClassConstant { .. }
                    | Node::ClassOf(_)
                    | Node::InstanceOf(..)
                    | Node::Not(_)
                    | Node::Negate(_)
                    | Node::Ternary { .. }
                    | Node::Match { .. } => true,
                    _ => false,
                };
                if !is_passive {
                    return Ok(false);
                }
            }
        }
        for name in called {
            if !self.is_passive(class, &name, seen)? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    pub fn has_unknown_count(&self, kind: &Type) -> Result<bool> {
        Ok(match (kind.kind, kind.class.as_deref()) {
            _ if kind.nullable => false,
            (Kind::Mixed, class) => class.is_none(),
            (Kind::Object, Some(class)) => self.is_passive(class, "count", &mut vec![])?,
            (Kind::Opaque, Some(class)) if self.project.is_own(class) => self.is_passive(class, "count", &mut vec![])?,
            (Kind::Opaque, class) => class.is_none_or(|class| matches!(class, "array" | "mixed") || !VALUES.contains(&class)),
            _ => false,
        })
    }

    fn is_value(&self, kind: &Type) -> Result<bool> {
        match (kind.kind, &kind.element) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null | Kind::Object, _) | (Kind::Array, None) => Ok(true),
            (Kind::Array, Some(element)) => self.is_value(element),
            (Kind::Opaque, _) => self.is_data(kind),
            _ => Ok(false),
        }
    }

    pub fn is_unknown(&self, kind: &Type) -> Result<bool> {
        Ok(kind.is_opaque() && !self.is_data(kind)?)
    }

    fn is_data(&self, kind: &Type) -> Result<bool> {
        if let (Kind::Array, Some(element)) = (kind.kind, &kind.element) {
            return self.is_data(element);
        }
        let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Opaque) else {
            return Ok(false);
        };
        if VALUES.contains(&class) {
            return Ok(true);
        }
        for command in COMMANDS {
            if self.project.is_a(class, command)? {
                return Ok(false);
            }
        }
        let lineage = self.project.lineage(class)?;
        let is_stub = STUBS.iter().any(|name| attribute(lineage.iter().map(|class| &class.attributes), name).is_some());

        Ok(!is_stub && (self.project.exists(class)? || TIME_CLASSES.contains(&class)))
    }

    fn declared_result_class(&self, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if TIME_CLASSES.contains(&class) {
            return Ok(match name.to_ascii_lowercase().as_str() {
                "format" => Type::opaque("string"),
                "gettimestamp" => Type::opaque("int"),
                "settimezone" | "modify" | "add" | "sub" | "settime" | "setdate" => Type::opaque("DateTimeImmutable"),
                _ => Kind::Opaque.into(),
            });
        }
        let Some(method) = self.project.method(class, name)? else {
            let lineage = self.project.lineage(class)?;
            let documented = lineage.iter().flat_map(|class| &class.doc_methods).find(|(method, _)| method.eq_ignore_ascii_case(name));
            return Ok(match documented {
                Some((_, hint)) => match self.stub(hint, &HashMap::new())? {
                    Some(stub) => stub,
                    None if matches!(hint, Hint::Name(name) if !VALUES.contains(&name.as_str())) => declared_class(Some(hint), class),
                    None => Kind::Opaque.into(),
                },
                None => Kind::Opaque.into(),
            });
        };
        if let Some(stub) = self.documented_stub(&method, arguments, environment)? {
            return Ok(stub);
        }

        Ok(declared_class(method.result.as_ref(), class))
    }

    fn class_text(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<String> {
        let text = self.project.text(expression, &environment.scope);
        if text.is_err()
            && let Node::Variable(_) = expression.node
            && let Type { kind: Kind::String, class: Some(class), .. } = self.of(expression, environment)?
        {
            return Ok(class);
        }

        text
    }

    fn documented_stub(&self, method: &Function, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<Type>> {
        let mut bound = HashMap::new();
        for (template, parameter) in &method.templates {
            let position = method.parameters.iter().position(|other| other.name == *parameter);
            if let Some(value) = position.and_then(|position| argument(arguments, position, parameter))
                && let Ok(class) = self.class_text(value, environment)
            {
                bound.insert(template.clone(), class);
            }
        }

        Ok(method.doc_result.as_ref().map(|doc| self.stub(doc, &bound)).transpose()?.flatten())
    }

    pub fn documented_elements(&self, hint: &Hint) -> Result<Objects> {
        match hint {
            Hint::Nullable(inner) => self.documented_elements(inner),
            Hint::Generic(name, arguments) if DOCUMENTED_LISTS.contains(&name.as_str()) => match arguments.last() {
                Some(element) => Ok(Type::list(Some(self.declared(Some(element))?)).objects),
                None => Ok(Objects::None),
            },
            _ => Ok(Objects::None),
        }
    }

    fn stub(&self, hint: &Hint, bound: &HashMap<String, String>) -> Result<Option<Type>> {
        let class = |hint: &Hint| match hint {
            Hint::Name(name) => Some(bound.get(name).unwrap_or(name).clone()),
            _ => None,
        };
        let proxy_kind = |proxy: &str| match proxy {
            ACTIVITY_PROXY => Some(Kind::Activity),
            CHILD_PROXY => Some(Kind::Child),
            _ => None,
        };
        let (kind, class) = match hint {
            Hint::Generic(proxy, arguments) => match (proxy_kind(proxy), arguments.as_slice()) {
                (Some(kind), [argument]) => (kind, class(argument)),
                _ => return Ok(None),
            },
            Hint::Union(members) => {
                let Some(kind) = members.iter().find_map(|member| match member {
                    Hint::Name(proxy) | Hint::Generic(proxy, _) => proxy_kind(proxy),
                    _ => None,
                }) else {
                    return Ok(None);
                };
                let interface = members.iter().filter_map(class).find(|name| proxy_kind(name).is_none());
                (kind, interface)
            }
            _ => return Ok(None),
        };
        let Some(class) = class.filter(|class| self.project.exists(class).unwrap_or(false)) else {
            return Ok(None);
        };

        Ok(Some(Type { class: Some(class), options: StubOptions { id: OperationId::Foreign, ..StubOptions::default() }, ..kind.into() }))
    }

    fn refined(&self, name: &str, hint: Option<&Hint>) -> Result<Type> {
        let declared = self.declared(hint)?;
        if hint.is_none_or(|hint| matches!(hint, Hint::Name(name) if name == "mixed" || name == "Generator")) {
            self.untyped.borrow_mut().insert(name.into());
        }
        Ok(match self.options.operation(&self.options.results, name) {
            Some(values) if values.iter().any(has_object) && decodes_objects(hint, &declared) => Type::of_class(Kind::Object, STANDARD_OBJECT),
            Some(values) if declared.is(&[Kind::Mixed, Kind::Array]) => values.iter().map(of_value).fold(Kind::Never.into(), Type::join),
            None if hint.is_none() => Type::opaque(UNTYPED),
            None if !crate::model::has_value(self.project, name, &declared, self.options)? => {
                self.unvalued.borrow_mut().insert(name.into());
                match declared.is(&[Kind::Mixed, Kind::Generator]) && declared.class.is_none() {
                    true => Type::opaque(UNTYPED),
                    false => Type::unknown(&declared),
                }
            }
            _ => declared,
        })
    }

    fn declared_result(&self, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        let name = arguments.first().map(|argument| self.project.text(&argument.value, &environment.scope)).transpose()?;
        self.named_result(&name.unwrap_or_default(), arguments, position, environment)
    }

    fn named_result(&self, name: &str, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        let declared = argument(arguments, position, "returnType").map(|value| self.project.text(value, &environment.scope)).transpose()?.map(Hint::Name);

        Ok(operation(name, self.refined(name, declared.as_ref())?))
    }

    pub fn wide_alternatives(&self) -> bool {
        self.options.alternatives == Some(Alternatives::Types) && !self.options.small_world
    }

    pub fn results(&self, name: &str) -> &[Value] {
        self.options.operation(&self.options.results, name).map_or(&[], Vec::as_slice)
    }

    fn user_method(&self, at: &At, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let method = self.project.method_at(at, class, name)?;
        if !self.project.is_own(class) {
            if let Some(stub) = self.documented_stub(&method, arguments, environment)? {
                return Ok(stub);
            }
            if matches!(&method.doc_result, Some(Hint::Generic(proxy, _)) if [ACTIVITY_PROXY, CHILD_PROXY].contains(&proxy.as_str())) {
                return Ok(declared_class(method.result.as_ref(), class));
            }
        }
        let called = self.call(class, &method, arguments, environment)?;
        let (returned, _) = self.guarded(call_key(class, &method), || self.returned(&called))?;
        if method.is_generator() {
            return Ok(Type::containing(Kind::Generator, Some(returned)));
        }
        let declared = self.declared(method.result.as_ref())?;
        if !returned.is_static()
            && let Some(stub) = method.doc_result.as_ref().map(|doc| self.stub(doc, &HashMap::new())).transpose()?.flatten()
        {
            return Ok(stub);
        }

        Ok(match declared.kind {
            Kind::Int | Kind::String | Kind::Bool | Kind::Object | Kind::Enum if returned.is_opaque() => Type::unknown(&declared),
            _ if declared.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Object, Kind::Enum]) => declared,
            _ => returned,
        })
    }

    fn result(&self, callback: Option<&Expr>, environment: &Rc<Environment>) -> Result<Type> {
        let callback = callback.map(|callback| self.of(callback, environment)).transpose()?;

        Ok(match callback.as_ref().and_then(Type::closure) {
            Some(closure) => settled(self.returned(closure)?),
            None => Kind::Mixed.into(),
        })
    }

    pub fn enum_cases(&self, at: &At, class: &str, name: &str, environment: &Rc<Environment>) -> Result<Option<Expr>> {
        if !name.eq_ignore_ascii_case("cases") {
            return Ok(None);
        }
        let class = self.static_class(class, environment)?;
        let Some(found) = self.project.find(&class)?.filter(|found| found.kind == ClassKind::Enum) else { return Ok(None) };
        let case = |name: &str| Expr { at: at.clone(), node: Node::ClassConstant { class: class.clone(), name: name.into() } };
        let cases = found.constants.iter().filter(|constant| constant.is_case);

        Ok(Some(Expr { at: at.clone(), node: Node::Array(cases.map(|constant| Some(Item { key: None, value: case(&constant.name) })).collect()) }))
    }

    fn static_method(&self, at: &At, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if let Some(cases) = self.enum_cases(at, class, name, environment)? {
            return self.of(&cases, environment);
        }
        let argument = arguments.first().map(|argument| &argument.value);
        match class {
            PROMISE => {
                let values = argument.map_or_else(|| Ok(Kind::Mixed.into()), |argument| self.of(argument, environment))?;
                let started = values.element.as_ref().filter(|element| element.kind == Kind::Promise).and_then(|element| element.class.clone());
                let element = settled(values.element_or_mixed());
                Ok(match name {
                    "all" => Type::promise(Type::list(Some(element))),
                    "any" | "race" => Type { class: started, ..Type::promise(element) },
                    "resolve" => Type::promise(settled(values)),
                    _ => return Err(Error::at(at, format!("Unsupported call Promise::{name}()"))),
                })
            }
            WORKFLOW => self.workflow_method(at, name, arguments, environment),
            "parent" => self.user_method(at, &self.project.parent(&environment.scope)?, name, arguments, environment),
            "self" => self.user_method(at, &environment.scope, name, arguments, environment),
            "static" => self.user_method(at, &environment.class, name, arguments, environment),
            _ if self.project.is_a(&environment.class, class)? || self.project.is_own(class) => self.user_method(at, class, name, arguments, environment),
            _ => self.declared_result_class(class, name, arguments, environment),
        }
    }

    fn workflow_method(&self, at: &At, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let first = arguments.first().map(|argument| &argument.value);
        let class = || first.map(|class| self.class_text(class, environment)).transpose();
        let options = |position| self.stub_options(argument(arguments, position, "options"), environment);

        Ok(match name {
            "newActivityStub" => Type { class: class()?, options: options(1)?, ..Kind::Activity.into() },
            "newUntypedActivityStub" => Type { options: options(0)?, ..Kind::Activity.into() },
            "newChildWorkflowStub" => Type { class: class()?, options: options(1)?, ..Kind::Child.into() },
            "newUntypedChildWorkflowStub" => Type { options: StubOptions { workflow: class()?, ..options(1)? }, ..Kind::Child.into() },
            "newContinueAsNewStub" => Type { class: class()?, ..Kind::ContinueAsNew.into() },
            "newNexusServiceStub" => Type { class: class()?, options: options(1)?, ..Kind::Nexus.into() },
            "newUntypedNexusServiceStub" => Type { options: options(0)?, ..Kind::Nexus.into() },
            "executeActivity" | "executeChildWorkflow" | "executeNexusOperation" => self.declared_result(arguments, 3, environment)?,
            "continueAsNew" => Type::promise(Kind::Mixed),
            "timer" => Type::promise(Type::opaque(ENCODED_VALUES)),
            "await" => Type::promise(Kind::Null),
            "awaitWithTimeout" => Type::promise(Kind::Bool),
            "getVersion" => Type::promise(Kind::Int),
            "sideEffect" => Type::promise(self.result(first, environment)?),
            "uuid" | "uuid4" | "uuid7" => Type::promise(Type::opaque("Ramsey\\Uuid\\UuidInterface")),
            "async" | "asyncDetached" => Type::containing(Kind::Scope, Some(self.result(first, environment)?)),
            "runLocked" => Type::containing(Kind::Scope, Some(self.result(argument(arguments, 1, "callable"), environment)?)),
            "allHandlersFinished" => Kind::Bool.into(),
            "getInfo" => Type::opaque("Temporal\\Workflow\\WorkflowInfo"),
            "now" => Type::opaque("DateTimeInterface"),
            "isReplaying" => Kind::Bool.into(),
            "upsertSearchAttributes" | "upsertTypedSearchAttributes" | "upsertMemo" => Kind::Null.into(),
            "getLogger" => Kind::Logger.into(),
            _ => return Err(Error::at(at, format!("Unsupported call Workflow::{name}()"))),
        })
    }

    pub fn is_setter(&self, class: &str, name: &str) -> Result<bool> {
        if !name.starts_with("with") {
            return Ok(false);
        }
        if class.starts_with("Temporal\\") && class.ends_with("Options") {
            return Ok(true);
        }
        if self.project.find(class)?.is_none() || self.project.method(class, name)?.is_some() {
            return Ok(false);
        }
        let lineage = self.project.lineage(class)?;
        let documented = lineage.iter().flat_map(|class| &class.doc_methods).find(|(method, _)| method.eq_ignore_ascii_case(name));
        Ok(matches!(documented, Some((_, Hint::Name(hint))) if ["self", "static", "$this"].contains(&hint.as_str()) || hint == class))
    }

    pub fn stub_options(&self, expression: Option<&Expr>, environment: &Rc<Environment>) -> Result<StubOptions> {
        let Some(expression) = expression else {
            return Ok(StubOptions::default());
        };
        match &expression.node {
            Node::Null => Ok(StubOptions::default()),
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class.ends_with("\\LocalActivityOptions") => {
                Ok(StubOptions { local: true, ..StubOptions::default() })
            }
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class.starts_with("Temporal\\") && class.ends_with("Options") => {
                Ok(StubOptions::default())
            }
            Node::Method { owner, name, arguments } if matches!(&owner.node, Node::Variable(this) if this == "this") && !name.starts_with("with") => {
                self.helper_options(&environment.class, name, arguments, expression, environment)
            }
            Node::StaticMethod { class, name, arguments } => {
                self.helper_options(&self.static_class(class, environment)?, name, arguments, expression, environment)
            }
            Node::Method { owner, name, arguments } => {
                let options = self.stub_options(Some(owner), environment)?;
                self.set_option(options, name, arguments, environment)
            }
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.stub_options(Some(value), environment),
                None => Err(Error::at(&expression.at, "The options are not constant")),
            },
            _ => Err(Error::at(&expression.at, "The options are not constant")),
        }
    }

    fn helper_options(&self, class: &str, name: &str, arguments: &[Argument], call: &Expr, environment: &Rc<Environment>) -> Result<StubOptions> {
        let Some(method) = self.project.method(class, name)? else {
            return Err(Error::at(&call.at, "The options are not constant"));
        };
        let Some(returned) = single_return(&method) else {
            return Err(Error::at(&call.at, "The options are not constant"));
        };
        let called = self.call(class, &method, arguments, environment)?;

        self.stub_options(Some(returned), &called)
    }

    fn built(&self, builder: &Expr, result: Type, environment: &Rc<Environment>) -> Result<Type> {
        if result.is(&[Kind::Activity, Kind::Child]) && result.options.id == OperationId::Foreign {
            return Ok(Type { options: self.builder_options(builder, result.options.clone(), environment)?, ..result });
        }

        Ok(result)
    }

    fn builder_options(&self, expression: &Expr, built: StubOptions, environment: &Rc<Environment>) -> Result<StubOptions> {
        if let Node::Method { owner, name, arguments } = &expression.node
            && let Some(class) = self.of(owner, environment)?.class
            && self.is_setter(&class, name)?
        {
            let options = self.builder_options(owner, built, environment)?;
            return self.set_option(options, name, arguments, environment);
        }
        if let Node::StaticMethod { class, name, arguments } = &expression.node
            && let Some((method, called)) = self.static_call(class, name, arguments, environment)?
            && let Some(returned) = single_return(&method)
        {
            return self.builder_options(returned, built, &called);
        }

        Ok(built)
    }

    fn static_class(&self, class: &str, environment: &Rc<Environment>) -> Result<String> {
        Ok(match class {
            "self" => environment.scope.clone(),
            "static" => environment.class.clone(),
            "parent" => self.project.parent(&environment.scope)?,
            _ => class.to_string(),
        })
    }

    fn static_call(&self, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<(Rc<Function>, Rc<Environment>)>> {
        let class = self.static_class(class, environment)?;
        let Some(method) = self.project.method(&class, name)? else {
            return Ok(None);
        };
        let called = self.call(&class, &method, arguments, environment)?;

        Ok(Some((method, called)))
    }

    fn set_option(&self, mut options: StubOptions, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<StubOptions> {
        let text = || match arguments.first().and_then(|value| self.project.text(constant(&value.value, &environment.function), &environment.class).ok()) {
            Some(text) if text.is_empty() => OperationId::Generated,
            Some(text) => OperationId::Explicit(text),
            None => OperationId::Unknown,
        };
        match name {
            "withActivityId" | "withWorkflowId" => options.id = text(),
            "withEndpoint" => options.endpoint = text(),
            "withService" => options.service = text(),
            _ => {}
        }
        if name == "withCancellationType" {
            let value = arguments.first().map(|argument| self.project.evaluate(&argument.value, &environment.scope)).transpose()?;
            options.cancellation = value.and_then(|value| value.get("value").cloned().unwrap_or(value).as_i64());
        }
        if name == "withRetryOptions" {
            let attempts = arguments.first().and_then(|argument| self.maximum_attempts(&argument.value, environment));
            options.attempts = attempts.flatten();
            options.unknown_attempts = attempts.is_none();
        }

        Ok(options)
    }

    fn maximum_attempts(&self, expression: &Expr, environment: &Rc<Environment>) -> Option<Option<i64>> {
        match &expression.node {
            Node::Method { name, arguments, .. } if name == "withMaximumAttempts" => {
                let value = constant(arguments.first().map(|argument| &argument.value)?, &environment.function);
                self.project.evaluate(value, &environment.scope).ok().and_then(|value| value.as_i64()).map(Some)
            }
            Node::Method { owner, .. } => self.maximum_attempts(owner, environment),
            Node::Variable(name) => self.maximum_attempts(single_assignment(&environment.function, name)?, environment),
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class == RETRY_OPTIONS => Some(None),
            Node::StaticMethod { class, name, arguments } => {
                let (method, called) = self.static_call(class, name, arguments, environment).ok()??;
                self.maximum_attempts(single_return(&method)?, &called)
            }
            _ => None,
        }
    }

    pub fn unknown_origin(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<(String, Action<'static>)> {
        Ok(self.origin(expression, environment, ORIGIN_DEPTH)?.unwrap_or_else(|| ("on a value that the model does not know".into(), Action::Run)))
    }

    pub fn opaque_source(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<(String, Action<'static>)>> {
        let mut parts = vec![];
        expression.walk(&mut |part| parts.push(part));
        for part in parts {
            if self.of(part, environment)?.is_opaque()
                && let Some(found) = self.origin(part, environment, ORIGIN_DEPTH)?
            {
                return Ok(Some(found));
            }
        }

        Ok(None)
    }

    fn origin(&self, expression: &Expr, environment: &Rc<Environment>, depth: usize) -> Result<Option<(String, Action<'static>)>> {
        let source = "has no source in the project";
        Ok(match &expression.node {
            _ if depth == 0 => None,
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.origin(value, environment, depth - 1)?,
                None => None,
            },
            Node::Method { owner, name, arguments } => {
                let holder = self.of(owner, environment)?;
                match holder.class.as_deref().filter(|_| !self.is_unknown(&holder).unwrap_or(true)) {
                    Some(class) if self.project.find(class)?.is_none() && !TIME_CLASSES.contains(&class) && !is_built_in(class) => {
                        Some((format!("{}->{name}(): the class {class} {source}", short_name(class)), INSTALL))
                    }
                    Some(class) => Some(self.returned_origin(format!("{}->{name}()", short_name(class)), class, name, arguments, environment, depth)?),
                    None => self.origin(owner, environment, depth - 1)?,
                }
            }
            Node::StaticMethod { class, name, arguments } => {
                let class = self.static_class(class, environment)?;
                if self.project.find(&class)?.is_none() {
                    return Ok(Some((format!("{}::{name}(): the class {class} {source}", short_name(&class)), INSTALL)));
                }
                Some(self.returned_origin(format!("{}::{name}()", short_name(&class)), &class, name, arguments, environment, depth)?)
            }
            Node::Function { name, fallback, .. } => {
                let name = fallback.as_deref().unwrap_or(name);
                if is_built_in_function(name) {
                    Some((format!("{name}(): a PHP function with a result that the model does not know"), Action::Run))
                } else {
                    Some((format!("{name}(): the project and its installed packages do not define the function {name}()"), INSTALL))
                }
            }
            Node::Yield(Some(_)) if let Some(name) = self.untyped_operation(expression, environment)? => {
                Some((format!("the result of {name}, which has no declared type"), UNTYPED_RESULT))
            }
            Node::Yield(Some(_)) if let Some(name) = self.operation_name(expression, environment)? => {
                Some((format!("the result of {name}, for which the tool has no value"), NO_RESULT))
            }
            Node::Interpolated(_) | Node::Binary(..) | Node::Cast(..) => {
                for part in expression.children() {
                    if let Some(found) = self.origin(part, environment, depth - 1)? {
                        return Ok(Some(found));
                    }
                }
                None
            }
            _ => None,
        })
    }

    fn returned_origin(
        &self,
        call: String,
        class: &str,
        name: &str,
        arguments: &[Argument],
        environment: &Rc<Environment>,
        depth: usize,
    ) -> Result<(String, Action<'static>)> {
        let Some(method) = self.project.method(class, name)? else {
            return Ok((format!("{call}: the model does not know the result of the method {class}::{name}()"), Action::Run));
        };
        let label = format!("{call}: the method {class}::{name}()");
        if let Some(missing) = self.missing_class(method.result.as_ref())? {
            return Ok((format!("{label} returns {missing}, a class that has no source in the project"), INSTALL));
        }
        if let Some(value) = single_return(&method)
            && let Ok(called) = self.call(class, &method, arguments, environment)
            && let Some((inner, action)) = self.origin(value, &called, depth - 1)?
        {
            return Ok((format!("{label} returns the value of {inner}"), action));
        }
        if method.result.is_none() {
            return Ok((format!("{label} has no return type"), DECLARE_RETURN));
        }

        Ok((format!("{label} returns a value that the model does not know"), Action::Run))
    }

    fn missing_class(&self, hint: Option<&Hint>) -> Result<Option<String>> {
        Ok(match hint {
            Some(Hint::Name(name) | Hint::Generic(name, _)) if name.contains('\\') => self.project.find(name)?.is_none().then(|| name.clone()),
            Some(Hint::Nullable(inner)) => self.missing_class(Some(inner))?,
            Some(Hint::Union(members)) => {
                let mut missing = None;
                for member in members {
                    missing = missing.or(self.missing_class(Some(member))?);
                }
                missing
            }
            _ => None,
        })
    }

    pub fn untyped_operation(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        let Some(name) = self.operation_name(expression, environment)? else { return Ok(None) };
        let result = self.of(expression, environment)?;

        Ok((result.is_untyped() && !self.unvalued.borrow().contains(&name)).then_some(name))
    }

    pub fn operation_name(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        match &expression.node {
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.operation_name(value, environment),
                None => Ok(None),
            },
            Node::Yield(Some(value)) => {
                let promise = self.of(value, environment)?;
                Ok(promise.class.filter(|_| promise.kind == Kind::Promise))
            }
            _ => Ok(None),
        }
    }

    pub fn lost_attempts(&self) -> usize {
        self.options.lost_attempts
    }

    fn function(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if let Some(argument) = arguments.iter().find(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return self.unpacked_function(&argument.value.at, name, arguments, environment);
        }
        let mut types = vec![];
        for argument in arguments {
            let kind = self.of(&argument.value, environment)?;
            types.push(if name == "sprintf" && self.has_unknown_text(&kind)? { Type::opaque("string") } else { kind });
        }
        if let ("count", Some(counted)) = (name, types.first())
            && self.has_unknown_count(counted)?
        {
            return Ok(Type::opaque("int"));
        }
        if let Some(described) = described_function(name, &types) {
            return Ok(described);
        }

        Ok(match name {
            _ if !is_built_in_function(name) => Type::opaque("mixed"),
            _ => {
                let shared = |kind: &Type| kind.objects != Objects::None || kind.is(&[Kind::Object, Kind::Closure, Kind::Mixed]);
                let changes = |position: usize, argument: &Argument| {
                    let reference = match argument.name {
                        Some(_) => has_reference_parameter(name),
                        None => is_reference_parameter(name, position),
                    };
                    reference && is_place(&argument.value)
                };
                let mut passed = arguments.iter().zip(&types).enumerate();
                if let Some((_, (argument, _))) = passed.find(|(position, (argument, kind))| changes(*position, argument) || shared(kind)) {
                    let reason = format!("Unsupported variable argument of the built-in function {name}(), which the model does not know");
                    return Err(Error::at(&argument.value.at, reason));
                }
                match built_in_result(name) {
                    Some(result @ ("int" | "string" | "bool" | "float" | "array")) => Type::opaque(result),
                    Some("true" | "false") => Type::opaque("bool"),
                    _ => Type::opaque("mixed"),
                }
            }
        })
    }
}

impl Types<'_> {
    fn unpacked_function(&self, at: &At, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let kind = match name {
            "count" | "array_sum" | "abs" | "min" | "max" | "strlen" | "mb_strlen" => Kind::Int,
            "in_array" | "array_key_exists" | "is_null" | "str_contains" | "str_starts_with" | "is_array" | "is_string" | "is_int" | "is_bool" => Kind::Bool,
            "sprintf" | "implode" | "trim" | "strtolower" | "strtoupper" => Kind::String,
            _ => return Err(Error::at(at, "Unsupported argument unpacking")),
        };
        for argument in arguments {
            let Node::Unpack(value) = &argument.value.node else {
                self.of(&argument.value, environment)?;
                continue;
            };
            let unpacked = self.of(value, environment)?;
            if unpacked.nullable || !(unpacked.kind == Kind::Array || unpacked.kind == Kind::Opaque && unpacked.class.as_deref() == Some("array")) {
                return Err(Error::at(&argument.value.at, "Unsupported argument unpacking of a value that is not an array"));
            }
        }

        Ok(Type::opaque(kind.to_string()))
    }
}

const ORIGIN_DEPTH: usize = 8;

fn single_return(method: &Function) -> Option<&Expr> {
    let returns: Vec<&Expr> = statements(&method.body)
        .into_iter()
        .filter_map(|statement| match &statement.kind {
            StatementKind::Return(value) => value.as_ref(),
            _ => None,
        })
        .collect();
    match returns[..] {
        [value] => Some(value),
        _ => None,
    }
}

fn same(id: OperationId, other: OperationId) -> OperationId {
    if id == other { id } else { OperationId::Unknown }
}

fn operation(name: &str, result: Type) -> Type {
    Type { class: Some(name.into()), ..Type::promise(result) }
}

pub fn is_described_function(name: &str) -> bool {
    described_function(name, &[]).is_some()
}

fn described_function(name: &str, types: &[Type]) -> Option<Type> {
    let first = || types.first().cloned().unwrap_or_else(|| Kind::Mixed.into());
    let computed = |kind: Kind| if types.iter().any(Type::is_opaque) { Type::opaque(kind.to_string()) } else { Type::from(kind) };

    Some(match name {
        "count" => Kind::Int.into(),
        "array_sum" | "abs" | "min" | "max" | "intdiv" => computed(Kind::Int),
        "in_array" | "array_key_exists" | "is_null" => computed(Kind::Bool),
        "sprintf" | "implode" | "trim" | "strtolower" | "strtoupper" => computed(Kind::String),
        "strlen" | "mb_strlen" => computed(Kind::Int),
        "str_contains" | "str_starts_with" | "is_array" | "is_string" | "is_int" | "is_bool" => computed(Kind::Bool),
        "array_merge" | "array_values" | "array_slice" if types.iter().any(|kind| matches!(kind.objects, Objects::Keys(_) | Objects::Unknown)) => {
            Type { objects: Objects::Unknown, ..first() }.without_keys()
        }
        "array_merge" if types.iter().any(Type::is_opaque) => Type::opaque("array"),
        "array_merge" => {
            let merged = types.iter().cloned().reduce(Type::join).unwrap_or_else(|| Type::list(None));
            let is_renumbered = merged.keys.iter().any(|keys| keys.iter().any(|(key, _)| key.parse::<i64>().is_ok()));
            if is_renumbered { merged.without_keys() } else { merged }
        }
        "array_keys" if types.first().is_some_and(is_unknown_array) => Type::opaque("array"),
        "array_filter" | "array_fill_keys" if types.first().is_some_and(Type::is_opaque) => Type::opaque("array"),
        "array_slice" if types.iter().skip(1).any(Type::is_opaque) => Type::opaque("array"),
        "random_int" => Type::opaque("int"),
        "usleep" | "error_log" => Kind::Null.into(),
        "array_shift" | "array_pop" => first().without_keys().at_key(None, 0),
        "array_values" | "array_filter" | "array_slice" => first().without_keys(),
        "array_keys" => Type::list(Some(Kind::Mixed.into())),
        "range" => Type::list(Some(Kind::Int.into())),
        "array_fill_keys" => Type::list(types.get(1).cloned()),
        _ => return None,
    })
}

fn constant_type(value: Result<Value>) -> Result<Type> {
    match value {
        Err(Error::Unsupported { reason, .. }) if reason == NOT_CONSTANT => Ok(Type::opaque(UNTYPED)),
        value => Ok(of_value(&value?)),
    }
}

fn is_place(expression: &Expr) -> bool {
    matches!(expression.node, Node::Variable(_) | Node::Property { .. } | Node::Index { .. })
}

fn constant<'e>(expression: &'e Expr, function: &'e Function) -> &'e Expr {
    match &expression.node {
        Node::Variable(name) => single_assignment(function, name).map_or(expression, |value| constant(value, function)),
        _ => expression,
    }
}

fn single_assignment<'e>(function: &'e Function, name: &str) -> Option<&'e Expr> {
    if function.parameters.iter().any(|parameter| parameter.name == name) {
        return None;
    }
    let is_variable = |expression: &Expr| matches!(&expression.node, Node::Variable(other) if other == name);
    let mentions = |expression: &Expr| expression.any(&mut |node| matches!(node, Node::Variable(other) if other == name));
    let mut values = vec![];
    let mut is_changed = false;
    for statement in statements(&function.body) {
        match &statement.kind {
            StatementKind::Foreach { key, value, .. } => is_changed |= mentions(value) || key.as_ref().is_some_and(mentions),
            StatementKind::Try { catches, .. } => is_changed |= catches.iter().any(|catch| catch.variable.as_deref() == Some(name)),
            StatementKind::Unset(values) => is_changed |= values.iter().any(mentions),
            _ => {}
        }
        for expression in expressions(statement) {
            match &expression.node {
                Node::Assign(left, right) if is_variable(left) => values.push(&**right),
                Node::Assign(left, _) | Node::Compound(_, left, _) | Node::Increment { target: left, .. } => is_changed |= mentions(left),
                Node::Closure(closure) => is_changed |= closure.uses.iter().any(|item| item.name == name && item.by_reference),
                _ => {}
            }
        }
    }

    match values[..] {
        [value] if !is_changed && !mentions(value) => Some(value),
        _ => None,
    }
}

fn declared_class(hint: Option<&Hint>, class: &str) -> Type {
    match hint {
        Some(Hint::Name(name)) if name == "self" || name == "static" => Type::opaque(class),
        Some(Hint::Name(name)) if name == "mixed" => Kind::Opaque.into(),
        Some(Hint::Name(name)) => Type::opaque(name.as_str()),
        Some(Hint::Nullable(hint)) => declared_class(Some(hint), class).or_null(),
        _ => Kind::Opaque.into(),
    }
}

pub fn variadic(declared: Type, passed: Vec<Type>) -> Type {
    Type::list(Some(passed.into_iter().reduce(Type::join).unwrap_or(declared)))
}

pub fn check_type(declared: &Type, passed: &Type, at: &At) -> Result<()> {
    match mismatch(declared, passed) {
        Some(reason) => Err(Error::at(at, reason)),
        None => Ok(()),
    }
}

pub fn mismatch(declared: &Type, passed: &Type) -> Option<String> {
    const VALUES: [Kind; 4] = [Kind::Int, Kind::String, Kind::Bool, Kind::Array];
    let is_wrong = match passed.kind {
        Kind::Null => !declared.nullable && !declared.is(&[Kind::Null, Kind::Mixed]),
        _ => declared.kind != passed.kind && declared.kind != Kind::Mixed && passed.is(&VALUES),
    };

    is_wrong.then(|| format!("The type {} does not accept the type {}", declared.kind, passed.kind))
}

pub fn has_object(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => items.iter().any(has_object),
        _ => false,
    }
}

pub fn decodes_objects(hint: Option<&Hint>, declared: &Type) -> bool {
    let named = match hint {
        Some(Hint::Nullable(inner)) => Some(inner.as_ref()),
        other => other,
    };

    matches!(named, Some(Hint::Name(name)) if name == "iterable") || (declared.kind == Kind::Mixed && declared.class.is_none())
}

pub fn of_value(value: &Value) -> Type {
    fn list<'a>(items: impl Iterator<Item = &'a Value>) -> Type {
        Type::list(items.map(of_value).reduce(Type::join))
    }

    match value {
        Value::Null => Kind::Null.into(),
        Value::Bool(_) => Kind::Bool.into(),
        Value::Number(_) => Kind::Int.into(),
        Value::String(_) => Kind::String.into(),
        Value::Array(items) => list(items.iter()),
        Value::Object(fields) => list(fields.values()),
    }
}

fn settled(value: Type) -> Type {
    if value.is(&[Kind::Promise, Kind::Scope]) { value.element_or_mixed() } else { value }
}

fn yielded(value: Type) -> Type {
    match value.kind {
        Kind::Promise | Kind::Scope | Kind::Generator | Kind::Deferred => value.element_or_mixed(),
        Kind::Object if value.class.as_deref() == Some(MUTEX) => Kind::Null.into(),
        _ => value,
    }
}

pub fn is_mutex(value: &Type) -> bool {
    value.class.as_deref() == Some(MUTEX)
}

fn is_called(method: &Function, methods: &[Rc<Function>]) -> bool {
    if !method.is_private || !method.attributes.is_empty() || method.name.starts_with("__") {
        return true;
    }

    methods.iter().any(|caller| mentions(&caller.body, &method.name))
}

fn mentions(body: &[Statement], method: &str) -> bool {
    body.iter().any(|statement| {
        statement.any(&mut |node| match node {
            Node::Method { name, .. } | Node::StaticMethod { name, .. } | Node::MethodReference { name, .. } | Node::String(name) => {
                name.eq_ignore_ascii_case(method)
            }
            Node::Closure(inner) => mentions(&inner.body, method),
            _ => false,
        })
    })
}

fn statements(body: &[Statement]) -> Vec<&Statement> {
    let mut result = vec![];
    for statement in body {
        statement.walk(&mut |statement| result.push(statement));
    }

    result
}

fn expressions(statement: &Statement) -> Vec<&Expr> {
    let mut result = vec![];
    for expression in statement.expressions() {
        expression.walk(&mut |expression| result.push(expression));
    }

    result
}
