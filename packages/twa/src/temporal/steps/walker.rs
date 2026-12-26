use super::errors::Errors;
use super::frame::{Entry, Frame, FrameId, Key};
use super::link::{Link, Links, Variable, plain};
use super::memory::{Memory, Records};
use super::reach::Reach;
use crate::flow::{Element, Name, Value};
use crate::graph::{self, FunctionId, Reason};
use crate::model::tree::{self, Action, Block, LabelId, Node, Operation, OperationId};
use crate::php::Project;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const LARGEST: usize = 20_000;
pub const TOO_LARGE: Reason = "the workflow has too many steps";
const NO_VALUE_IN_THE_TREE: Reason = "the tool cannot read this value";

pub struct Walker<'p> {
    pub project: &'p Project,
    pub reach: &'p Reach,
    pub errors: Errors<'p>,
    pub memory: Memory,
    pub frames: Records<Entry, Frame>,
    pub objects: Records<String, String>,
    pub operations: Records<Key, Operation>,
    pub scopes: Records<Key, ()>,
    pub conditions: Records<Key, Condition>,
    pub groups: Records<Key, Group>,
    pub keys: Records<Key, ()>,
    pub places: Records<graph::Place, graph::Place>,
    pub asides: BTreeMap<FrameId, Effects>,
    pub effects: Effects,
    pub reads_of_calls: BTreeMap<(FrameId, u32), BTreeSet<String>>,
    pub new_values: HashSet<(FrameId, u32)>,
    pub running: Vec<FunctionId>,
    pub guards: Vec<Vec<Vec<String>>>,
    pub not_known: BTreeSet<(tree::Place, Reason)>,
    pub labels: usize,
    pub size: usize,
}

#[derive(Clone, Default)]
pub struct Condition {
    pub names: BTreeSet<String>,
    pub timer: Option<OperationId>,
    pub waits_for_handlers: bool,
    pub locks: Option<usize>,
    pub reason: Option<Reason>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    All,
    Any,
    Race,
}

pub struct Group {
    pub kind: Kind,
    pub links: Links,
}

#[derive(Clone, Default)]
pub struct Effects {
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub asks_for_handlers: bool,
}

impl Effects {
    pub fn add(&mut self, other: &Self) {
        self.reads.extend(other.reads.iter().cloned());
        self.writes.extend(other.writes.iter().cloned());
        self.asks_for_handlers |= other.asks_for_handlers;
    }
}

pub struct Done {
    pub block: Block,
    pub links: Links,
}

impl Done {
    pub fn with(block: Block, link: Link) -> Self {
        let links = Links::from([link]);
        Self { block, links }
    }

    pub fn plain(block: Block) -> Self {
        Self::with(block, Link::Plain)
    }
}

impl<'p> Walker<'p> {
    pub fn new(project: &'p Project, reach: &'p Reach) -> Self {
        Self {
            project,
            reach,
            errors: Errors::new(&project.families),
            memory: Memory::default(),
            frames: Records::default(),
            objects: Records::default(),
            operations: Records::default(),
            scopes: Records::default(),
            conditions: Records::default(),
            groups: Records::default(),
            keys: Records::default(),
            places: Records::default(),
            asides: BTreeMap::new(),
            effects: Effects::default(),
            reads_of_calls: BTreeMap::new(),
            new_values: HashSet::new(),
            running: vec![],
            guards: vec![],
            not_known: BTreeSet::new(),
            labels: 0,
            size: 0,
        }
    }

    pub fn start_a_walk(&mut self) {
        self.memory.has_changed = false;
        self.errors.number();
        self.asides.clear();
        self.effects = Effects::default();
        self.not_known.clear();
        self.labels = 0;
        self.size = 0;
    }

    pub fn is_full(&self) -> bool {
        self.size > LARGEST
    }

    pub fn frame(&self, id: FrameId) -> &Frame {
        &self.frames.rows[id.0]
    }

    pub fn place(&mut self, frame: FrameId, line: u32) -> tree::Place {
        let function = self.project.graph.function(self.frame(frame).function);
        let file = function.place.as_ref().map(|place| place.file.clone());
        let place = graph::Place {
            file: file.unwrap_or_else(|| "".into()),
            line,
        };
        tree::Place(self.places.number(place.clone(), || place))
    }

    pub fn place_of(&mut self, function: FunctionId) -> tree::Place {
        let place = self.project.graph.function(function).place.clone();
        let place = place.unwrap_or(graph::Place {
            file: "".into(),
            line: 1,
        });
        tree::Place(self.places.number(place.clone(), || place))
    }

    pub fn object(&mut self, class: &str) -> usize {
        let name = class.to_ascii_lowercase();
        self.objects.number(name.clone(), || name)
    }

    pub fn key(&mut self, key: Key) -> usize {
        self.keys.number(key, || ())
    }

    pub fn label(&mut self) -> LabelId {
        self.labels += 1;
        LabelId(self.labels)
    }

    pub fn tell(&mut self, place: tree::Place, reason: Reason) -> Block {
        self.not_known.insert((place, reason));
        node(place, Action::WaitForUnknown)
    }

    pub fn variable(&self, frame: FrameId, name: &Name) -> Variable {
        let own = self.frame(frame);
        if let Name::Local(name) = name
            && let Some(shared) = own.shared.get(name)
        {
            return shared.clone();
        }
        Variable::of(name, frame, own.object)
    }

    pub fn value(&self, frame: FrameId, value: &Value) -> Links {
        match value {
            Value::Call(site) => self.memory.get(&Variable::Call(frame, *site)),
            Value::Yield(number) => self.memory.get(&Variable::Yield(frame, *number)),
            Value::Name(name) if is_this(name) => {
                Links::from([Link::Object(self.frame(frame).object)])
            }
            Value::Name(name) => self.memory.get(&self.variable(frame, name)),
            Value::Item(list) => self.items(&self.value(frame, list)),
            Value::List(elements) => {
                let mut links = plain();
                for element in elements {
                    links.extend(self.element(frame, element));
                }
                links
            }
            Value::Function(functions) => {
                let outer = self.frame(frame).function;
                let functions = functions.iter();
                let functions = functions.map(|function| self.reach.inside(*function, outer));
                functions
                    .map(|function| Link::Function(function, frame))
                    .collect()
            }
            Value::Plain => plain(),
            Value::NotKnown => Links::from([Link::NotKnown(NO_VALUE_IN_THE_TREE)]),
        }
    }

    pub fn element(&self, frame: FrameId, element: &Element) -> Links {
        match element {
            Element::One(value) => self.value(frame, value),
            Element::Each(list) => self.items(&self.value(frame, list)),
        }
    }

    pub fn items(&self, links: &Links) -> Links {
        let mut items = Links::new();
        for link in links {
            match link {
                Link::Object(object) => {
                    items.insert(Link::Plain);
                    items.extend(self.memory.fields_of(*object));
                }
                link => {
                    items.insert(*link);
                }
            }
        }
        items
    }
}

pub fn is_this(name: &Name) -> bool {
    matches!(name, Name::Local(name) if name == "this")
}

pub fn node(place: tree::Place, action: Action) -> Block {
    vec![Node { place, action }]
}
