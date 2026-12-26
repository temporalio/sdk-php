use super::frame::Entry;
use super::functions::Function;
use super::reach::Reach;
use super::statements::End;
use super::walker::{Walker, node};
use crate::graph::{self, FunctionId, Reason};
use crate::model::tree::{Action, Block, Handler, HandlerKind, Place, Workflow};
use crate::php::Project;
use crate::temporal::attributes::{SIGNAL_METHOD, UPDATE_METHOD, WORKFLOW_METHOD};
use std::collections::{BTreeMap, BTreeSet};

const ABANDON: &str = "HandlerUnfinishedPolicy::Abandon)";
const CONSTRUCTOR: &str = "__construct";

pub struct Roots {
    pub class: String,
    pub method: FunctionId,
    constructor: Option<FunctionId>,
    handlers: Vec<RootOfAHandler>,
}

struct RootOfAHandler {
    function: FunctionId,
    name: String,
    kind: HandlerKind,
    is_abandoned: bool,
}

pub struct Model {
    pub workflow: Workflow,
    pub places: Vec<graph::Place>,
    pub not_known: BTreeSet<(Place, Reason)>,
}

pub fn roots(project: &Project) -> Vec<Roots> {
    let graph = &project.graph;
    let mut classes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let starts = project.starts.iter();
    for start in starts.filter(|start| graph.function(start.row).container.is_none()) {
        classes.entry(start.class).or_default().push(start);
    }
    let workflows = classes.into_iter().flat_map(|(class, starts)| {
        let class = class.to_string();
        let method = |row: FunctionId| {
            let name = &graph.function(row).name;
            name.rsplit("::").next().unwrap_or_default().to_string()
        };
        let policy = |name: &str, attribute: &str| {
            let attribute = project.families.attribute_of(&class, name, attribute)?;
            let mut values = attribute.values.iter();
            Some(values.any(|value| value.to_string().ends_with(ABANDON)))
        };
        let handlers = || {
            let handlers = starts.iter().filter_map(|start| {
                let name = method(start.row);
                let signal =
                    policy(&name, SIGNAL_METHOD).map(|policy| (HandlerKind::Signal, policy));
                let update =
                    policy(&name, UPDATE_METHOD).map(|policy| (HandlerKind::Update, policy));
                let (kind, is_abandoned) = signal.or(update)?;
                Some(RootOfAHandler {
                    function: start.row,
                    name,
                    kind,
                    is_abandoned,
                })
            });
            handlers.collect()
        };
        let mut rows = starts.iter().map(|start| start.row);
        let constructor = rows.find(|row| method(*row).eq_ignore_ascii_case(CONSTRUCTOR));
        let methods = starts
            .iter()
            .filter(|start| policy(&method(start.row), WORKFLOW_METHOD[0]).is_some());
        let roots = methods.map(|start| Roots {
            class: class.clone(),
            method: start.row,
            constructor,
            handlers: handlers(),
        });
        roots.collect::<Vec<_>>()
    });
    workflows.collect()
}

pub fn model(project: &Project, reach: &Reach, roots: &Roots) -> Model {
    let mut walker = Walker::new(project, reach);
    loop {
        walker.start_a_walk();
        let mut body = vec![];
        if let Some(constructor) = roots.constructor {
            body = walker.root(&roots.class, constructor, false);
        }
        body.extend(walker.root(&roots.class, roots.method, true));
        let handlers = roots.handlers.iter().map(|handler| Handler {
            name: handler.name.clone(),
            place: walker.place_of(handler.function),
            kind: handler.kind,
            messages: 1,
            is_abandoned: handler.is_abandoned,
            body: walker.root(&roots.class, handler.function, true),
        });
        let handlers = handlers.collect();
        let is_done = !walker.memory.has_changed && !walker.errors.has_changed;
        if is_done || walker.is_full() {
            let workflow = Workflow {
                place: walker.place_of(roots.method),
                body,
                handlers,
                operations: walker.operations.rows,
                errors: walker.errors.count,
            };
            return Model {
                workflow,
                places: walker.places.rows,
                not_known: walker.not_known,
            };
        }
    }
}

impl Walker<'_> {
    fn root(&mut self, class: &str, id: FunctionId, is_a_task: bool) -> Block {
        let function = Function {
            id,
            creator: None,
            object: self.object(class),
        };
        let place = self.place_of(id);
        let frame = self.enter(Entry::Root(id), &function);
        let names = self.fill(frame, &function, &[]);
        let mut block = node(place, Action::Learn(names));
        if is_a_task {
            block.extend(self.run(frame, place, End::Task));
        } else {
            block.extend(self.run_inline(frame, place));
        }
        block
    }
}
