mod arithmetic;
mod array_keys;
mod bind;
mod call;
mod computes;
mod data;
mod declared;
mod documented;
mod environment;
mod expression;
pub(crate) mod function;
mod hook;
mod input;
mod join;
pub(crate) mod kind;
mod learn;
mod learned_facts;
mod library_result;
mod list_item;
mod live;
pub(crate) mod membership;
mod method;
mod options;
mod origin;
mod pairs;
mod passive;
mod property;
mod shape;
mod static_method;
pub(crate) mod syntax;
mod unknown_array;
mod variable;

use crate::ast::Expr;
use crate::ast::{Hint, Node};
use crate::breadth::Breadth;
use crate::cycles::Cycles;
use crate::operation_names::FoundNames;
use crate::options::{Alternatives, ModelOptions};
use crate::project::Project;
use crate::property_reads::PropertyReads;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeSet;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub use bind::{Misbinding, argument, bind, is_unpacked, variadic};
pub use data::{can_be_array, is_null_test, settled_item};
pub use declared::{NEXUS_PROXY, check_type, decodes_objects, has_object, mismatch, of_value};
pub use documented::DOCUMENTED_LISTS;
pub use environment::{Environment, Input};
pub use expression::is_unknown_array;
pub use function::item_callback;
pub use join::MIXED_CANCELLATION;
pub use kind::Kind;
pub use method::INPUT_METHODS;
pub(crate) use method::operation;
pub use options::is_options_class;
pub use property::REJECTED_VALUE;
pub use shape::{Objects, OperationId, StubOptions, Type, holds_generator, settled};
pub use static_method::{await_result, is_relative};
pub use syntax::{constant, expressions, is_mutex, single_return, statements};

pub const WORKFLOW: &str = "Temporal\\Workflow";
pub const PROMISE: &str = "Temporal\\Promise";
const DEFERRED: &str = "React\\Promise\\Deferred";
const SCOPE: &str = "Temporal\\Workflow\\CancellationScopeInterface";
pub const VALUES_INTERFACE: &str = "Temporal\\DataConverter\\ValuesInterface";
pub const ENCODED_VALUES: &str = "Temporal\\DataConverter\\EncodedValues";
const HEADER: &str = "Temporal\\Interceptor\\HeaderInterface";
pub const CONTEXT: &str = "Temporal\\Workflow\\WorkflowContextInterface";
pub const UNTYPED: &str = "mixed";
pub const NUMBER: &str = "int|float";
pub const VALUES: [&str; 11] = ["int", "string", "bool", "float", "null", "void", "array", "true", "false", "mixed", NUMBER];

pub const TIME_CLASSES: [&str; 4] = ["DateTimeInterface", "DateTimeImmutable", "DateTimeZone", "DateInterval"];
pub const ACTIVITY_PROXY: &str = "Temporal\\Internal\\Workflow\\ActivityProxy";
pub const EXECUTION: &str = "Temporal\\Workflow\\WorkflowExecution";
pub const CHILD_PROXY: &str = "Temporal\\Internal\\Workflow\\ChildWorkflowProxy";
pub const NEXUS_HANDLE: &str = "Temporal\\Workflow\\NexusOperationHandle";
pub const NEXUS_FAILURE: &str = "Temporal\\Exception\\Failure\\NexusOperationFailure";
pub const APPLICATION_FAILURE: &str = "Temporal\\Exception\\Failure\\ApplicationFailure";
pub const STANDARD_OBJECT: &str = "stdClass";

pub struct Types<'a> {
    pub project: &'a Project,
    pub hidden_object: Cell<bool>,
    pub in_condition: Cell<bool>,
    pub instance: RefCell<String>,
    pub unvalued: RefCell<HashSet<String>>,
    pub documented_results: RefCell<HashMap<String, Hint>>,
    unknown: RefCell<HashMap<String, Type>>,
    found_unknown: Cell<bool>,
    pub absent_tests: RefCell<BTreeSet<String>>,
    has_unknown_input: Cell<bool>,
    pub options: &'a ModelOptions,
    active: RefCell<HashSet<String>>,
    pub(crate) cycles: Cycles,
    pub(crate) reads: PropertyReads,
    properties: RefCell<HashMap<String, Type>>,
    pub(crate) operation_names: FoundNames,
    pub(crate) reachable_methods: OnceCell<Rc<Vec<Rc<Environment>>>>,
    pub closures: RefCell<HashMap<(*const u8, u32), Expr>>,
}

impl<'a> Types<'a> {
    pub fn new(project: &'a Project, options: &'a ModelOptions) -> Self {
        Self {
            project,
            options,
            hidden_object: Cell::new(false),
            in_condition: Cell::default(),
            instance: RefCell::default(),
            unvalued: RefCell::default(),
            documented_results: RefCell::default(),
            unknown: RefCell::default(),
            found_unknown: Cell::new(false),
            absent_tests: RefCell::default(),
            has_unknown_input: Cell::new(false),
            active: RefCell::default(),
            cycles: Cycles::default(),
            reads: PropertyReads::default(),
            properties: RefCell::default(),
            operation_names: FoundNames::default(),
            reachable_methods: OnceCell::new(),
            closures: RefCell::default(),
        }
    }

    pub fn forget(&self) -> bool {
        self.properties.borrow_mut().clear();
        self.unvalued.borrow_mut().clear();
        self.hidden_object.set(false);

        self.reads.is_stale(self.project) | self.found_unknown.replace(false)
    }

    pub fn takes_defaults(&self) -> bool {
        self.options.alternatives != Some(Alternatives::Types)
    }

    pub fn breadth(&self) -> Breadth {
        if self.options.alternatives == Some(Alternatives::Types) { self.options.breadth } else { Breadth::Small }
    }
}

pub fn is_replaying(node: &Node) -> bool {
    matches!(node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name == "isReplaying")
}
