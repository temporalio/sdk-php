use super::frame::{FrameId, Key};
use super::functions::{Argument, Function};
use super::link::{Link, Links, Variable, plain};
use super::meaning::{NO_STEP, meaning};
use super::stubs::{is_a_workflow, stub_of_type};
use super::walker::{Done, Walker, is_this, node};
use crate::flow::{self, Element, Value};
use crate::graph::{self, FunctionId, Reason};
use crate::model::tree::{Action, Block, Condition, Place};
use crate::temporal::closed::is_closed;

const NO_FUNCTION: Reason = "the code calls a function that is not known";
const NO_RESULT: Reason = "the value comes from code that is not known";
const NO_STUB: Reason = "the kind of the workflow stub is not known";
const NO_TARGET: Reason = "the target of the call is not known, and it can be a step";
const GIVEN_AWAY: Reason = "the code gives a function with steps to code that is not known";

pub struct Called<'p> {
    pub place: Place,
    pub frame: FrameId,
    pub site: u32,
    pub class: &'p str,
    pub method: &'p str,
    pub info: &'p graph::Call,
    pub object: Option<Links>,
    pub arguments: Vec<Argument>,
}

impl Called<'_> {
    pub fn key(&self, part: &'static str) -> Key {
        self.numbered_key(part, 0)
    }

    pub fn numbered_key(&self, part: &'static str, number: usize) -> Key {
        (self.frame, self.site, part, number)
    }

    pub fn argument(&self, position: u32) -> Links {
        let arguments = self.arguments.iter();
        let mut given = arguments.filter(|argument| argument.position == position);
        given
            .next()
            .map_or_else(Links::new, |argument| argument.links.clone())
    }

    pub fn is_a_call_of_a_value(&self) -> bool {
        let is_a_word = |letter: char| letter.is_alphanumeric() || letter == '_';
        self.class.is_empty() && self.object.is_some() && !self.method.chars().all(is_a_word)
    }
}

impl<'p> Walker<'p> {
    pub fn call(&mut self, frame: FrameId, place: Place, call: &'p flow::Call) -> Block {
        let function = self.frame(frame).function;
        let graph = &self.project.graph;
        let Some(id) = graph.calls_at(function, call.site).last() else {
            return self.tell_in_a_step(place, NO_FUNCTION);
        };
        let info = graph.call(*id);
        let (class, method) = info.name.rsplit_once("::").unwrap_or(("", &info.name));
        for value in call.object.iter().chain(values(call)) {
            self.read_values(frame, value);
        }
        let called = Called {
            place,
            frame,
            site: call.site,
            class,
            method,
            info,
            object: call.object.as_ref().map(|object| self.value(frame, object)),
            arguments: self.arguments(frame, call),
        };
        let outer = std::mem::take(&mut self.effects);
        let done = self.answer(&called);
        let effects = std::mem::replace(&mut self.effects, outer);
        let reads = effects.reads.clone();
        self.reads_of_calls.insert((frame, call.site), reads);
        self.effects.add(&effects);
        self.memory
            .put(Variable::Call(frame, call.site), &done.links);
        done.block
    }

    fn arguments(&self, frame: FrameId, call: &flow::Call) -> Vec<Argument> {
        let arguments = call.arguments.iter();
        let arguments = arguments.map(|argument| Argument {
            position: argument.position,
            links: self.element(frame, &argument.value),
            variable: match &argument.value {
                Element::One(Value::Name(name)) if !is_this(name) => {
                    Some(self.variable(frame, name))
                }
                _ => None,
            },
            is_unpacked: matches!(argument.value, Element::Each(_)),
        });
        arguments.collect()
    }

    fn answer(&mut self, called: &Called) -> Done {
        if called.class == "Generator" {
            return Done::plain(vec![]);
        }
        if let Some(object) = &called.object
            && let Some(done) = self.call_of_an_object(called, object)
        {
            return done;
        }
        if let Some(meaning) = meaning(&called.info.name) {
            return self.call_of_the_sdk(called, meaning);
        }
        if called.class == "Temporal\\Workflow"
            && NO_STEP.split_whitespace().any(|name| name == called.method)
        {
            return Done::plain(vec![]);
        }
        if let Some(stub) = stub_of_type(called.class, &self.project.families)
            && self.own_functions(called).is_empty()
        {
            let key = self.key(called.key("stub"));
            return self.call_of_a_stub(called, stub, key);
        }
        if called.info.target.nothing && is_a_workflow(called.class, &self.project.families) {
            return Done::with(self.tell(called.place, NO_STUB), Link::Plain);
        }
        let functions = self.own_functions(called);
        if !functions.is_empty() {
            return self.call_own(called, &functions);
        }
        self.call_of_others(called)
    }

    fn own_functions(&self, called: &Called) -> Vec<FunctionId> {
        let functions = called.info.target.functions.iter().copied();
        functions
            .filter(|function| self.project.is_own(*function))
            .filter(|function| self.project.tree(*function).is_some())
            .collect()
    }

    fn call_own(&mut self, called: &Called, functions: &[FunctionId]) -> Done {
        let mut links = Links::new();
        let mut ways = vec![];
        for (index, id) in functions.iter().enumerate() {
            let function = Function {
                id: *id,
                creator: None,
                object: self.object_of(called, *id),
            };
            let at = called.numbered_key("call", index);
            let done = self.call_function(at, called.place, &function, &called.arguments);
            links.extend(done.links);
            ways.push(done.block);
        }
        if called.method == "__construct" && called.object.is_none() {
            let object = self.object_of(called, functions[0]);
            links = Links::from([Link::Object(object)]);
        }
        let block = self.one_of(called.place, ways);
        Done { block, links }
    }

    fn object_of(&mut self, called: &Called, function: FunctionId) -> usize {
        let own = self.frame(called.frame).object;
        let Some(object) = &called.object else {
            let class = self.objects.rows[own].clone();
            let families = &self.project.families;
            let is_of_the_family = families.is_a(&class, called.class) == Some(true);
            let is_new =
                called.method == "__construct" && class == called.class.to_ascii_lowercase();
            if is_of_the_family && !is_new {
                return own;
            }
            return self.object(called.class);
        };
        let mut objects = object.iter().filter_map(|link| match link {
            Link::Object(object) => Some(*object),
            _ => None,
        });
        if let Some(object) = objects.next() {
            return object;
        }
        let name = &self.project.graph.function(function).name;
        let class = name.rsplit_once("::").map_or("", |(class, _)| class);
        self.object(class)
    }

    fn call_of_others(&mut self, called: &Called) -> Done {
        let target = &called.info.target;
        let functions = self.given_functions(called);
        let graph = &self.project.graph;
        let is_known = |function: &FunctionId| {
            let place = &graph.function(*function).place;
            place.as_ref().is_none_or(|place| is_closed(&place.file))
        };
        let is_known = !target.functions.is_empty() && target.functions.iter().all(is_known);
        let kept = called.arguments.iter().flat_map(|given| &given.links);
        let kept = kept.chain(called.object.iter().flatten()).copied();
        let mut links: Links = kept.filter(|link| link.is_kept_by_a_list()).collect();
        let mut block = vec![];
        if functions.iter().any(|link| self.is_a_step(*link)) {
            if is_known {
                let done = self.call_back(called, &functions);
                block.extend(done.block);
                links.extend(done.links);
            } else {
                block.extend(self.tell(called.place, GIVEN_AWAY));
            }
        } else if !functions.is_empty() {
            let done = self.call_back(called, &functions);
            block.extend(done.block);
            links.extend(done.links);
        }
        if target.unknown.is_some() && self.can_be_a_step(called) {
            block.extend(self.tell(called.place, NO_TARGET));
        }
        if is_known || target.nothing || called.class.starts_with("Temporal\\") {
            links.insert(Link::Plain);
        } else {
            links.insert(Link::NotKnown(NO_RESULT));
        }
        Done { block, links }
    }

    fn can_be_a_step(&self, called: &Called) -> bool {
        let is_data = called.object.as_ref();
        let is_data = is_data.is_none_or(|links| links.iter().eq([&Link::Plain]));
        let families = &self.project.families;
        let mut classes = called.class.split('|');
        let has_a_known_class = classes.any(|class| families.knows(class));
        !is_data
            && if has_a_known_class {
                self.reach.has_a_step(called.class, called.method, families)
            } else {
                self.reach.can_be_a_step(called.method)
            }
    }

    fn given_functions(&self, called: &Called) -> Vec<Link> {
        let links = called.arguments.iter();
        let links = links.flat_map(|given| self.functions_in(&given.links));
        links.collect()
    }

    pub fn is_a_step(&self, link: Link) -> bool {
        matches!(link, Link::Function(function, _) if self.reach.is_a_step(function))
    }

    fn call_back(&mut self, called: &Called, functions: &[Link]) -> Done {
        let items = called.arguments.iter();
        let items = items.flat_map(|given| self.items(&given.links));
        let items: Links = items
            .filter(|link| !matches!(link, Link::Function(..)))
            .collect();
        let given = [Argument {
            position: 0,
            links: if items.is_empty() { plain() } else { items },
            variable: None,
            is_unpacked: true,
        }];
        let mut links = Links::new();
        let mut body = vec![];
        for (index, link) in functions.iter().enumerate() {
            let at = called.numbered_key("callback", index);
            let done = self.call_link(at, called.place, *link, &given);
            body.extend(done.block);
            links.extend(done.links);
        }
        if !functions.iter().any(|link| self.is_a_step(*link)) {
            return Done { block: body, links };
        }
        let condition = Condition {
            key: format!("items of {}:{}", called.frame.0, called.site),
            names: vec![],
        };
        let block = node(called.place, Action::Each { condition, body });
        Done { block, links }
    }

    pub fn call_link(&mut self, at: Key, place: Place, link: Link, arguments: &[Argument]) -> Done {
        let Link::Function(id, creator) = link else {
            return Done::with(self.tell(place, NO_FUNCTION), Link::NotKnown(NO_RESULT));
        };
        if self.project.tree(id).is_none() {
            let name = &self.project.graph.function(id).name;
            if name == HANDLERS_FINISHED {
                self.effects.asks_for_handlers = true;
            }
            return Done::plain(vec![]);
        }
        let function = Function {
            id,
            creator: Some(creator),
            object: self.frame(creator).object,
        };
        self.call_function(at, place, &function, arguments)
    }

    pub fn call_a_value(&mut self, called: &Called, links: &Links) -> Done {
        let functions = self.functions_in(links);
        let own = self.own_functions(called);
        if functions.is_empty() && !own.is_empty() {
            return self.call_own(called, &own);
        }
        if functions.is_empty() {
            return Done::with(
                self.tell_in_a_step(called.place, NO_FUNCTION),
                Link::NotKnown(NO_RESULT),
            );
        }
        let mut found = Links::new();
        let mut ways = vec![];
        for (index, link) in functions.into_iter().enumerate() {
            let at = called.numbered_key("call", index);
            let done = self.call_link(at, called.place, link, &called.arguments);
            found.extend(done.links);
            ways.push(done.block);
        }
        let block = self.one_of(called.place, ways);
        Done {
            block,
            links: found,
        }
    }

    pub fn tell_in_a_step(&mut self, place: Place, reason: Reason) -> Block {
        if self.is_running_a_step() {
            self.tell(place, reason)
        } else {
            vec![]
        }
    }
}

const HANDLERS_FINISHED: &str = "Temporal\\Workflow::allHandlersFinished";

fn values(call: &flow::Call) -> impl Iterator<Item = &Value> {
    let arguments = call.arguments.iter();
    arguments.map(|argument| match &argument.value {
        Element::One(value) | Element::Each(value) => value,
    })
}
