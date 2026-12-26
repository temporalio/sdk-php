use super::calls::Called;
use super::errors::{ACTIVITY_FAILURE, CHILD_FAILURE, MESSAGE_FAILURE, NEXUS_FAILURE};
use super::frame::{FrameId, Key};
use super::link::{Link, Links, Stub};
use super::meaning::Meaning;
use super::stubs::{CallOfAStub, call_of};
use super::waits::name_of_mutex;
use super::walker::{Condition, Done, Effects, Group, Kind, Walker, node};
use crate::graph::Reason;
use crate::model::tree::{self, Action, Operation, OperationId, OperationKind, Place, ScopeKind};

const REGISTERED: Reason = "the code registers a handler with steps";
const MIXED: Reason = "the condition reads allHandlersFinished() together with other values";
const NO_CONDITION: Reason = "the condition is not known";
const WITH_A_PROMISE: Reason = "the code waits for a condition or a promise";

impl Walker<'_> {
    pub fn call_of_the_sdk(&mut self, called: &Called, meaning: Meaning) -> Done {
        let place = called.place;
        match meaning {
            Meaning::Timer => {
                self.start(called, "the timer", OperationKind::Timer, MESSAGE_FAILURE)
            }
            Meaning::ExecuteActivity => self.start(
                called,
                "the activity",
                OperationKind::Activity,
                ACTIVITY_FAILURE,
            ),
            Meaning::ExecuteChildWorkflow => {
                let kind = OperationKind::ChildWorkflow;
                self.start(called, "the child workflow", kind, CHILD_FAILURE)
            }
            Meaning::ExecuteNexusOperation => {
                let kind = OperationKind::Activity;
                self.start(called, "the Nexus operation", kind, NEXUS_FAILURE)
            }
            Meaning::Await => self.until(called, 0),
            Meaning::AwaitWithTimeout => self.until(called, 1),
            Meaning::Async(kind) => {
                let links = called.argument(0);
                self.start_a_scope(called, kind, &links)
            }
            Meaning::RunLocked => self.run_locked(called),
            Meaning::All => self.group(called, Kind::All),
            Meaning::Any => self.group(called, Kind::Any),
            Meaning::Race => self.group(called, Kind::Race),
            Meaning::NewStub(stub) => {
                let key = self.key(called.key("stub"));
                Done::with(vec![], Link::Stub(stub, key))
            }
            Meaning::ContinueAsNew => Done::plain(node(place, Action::ContinueAsNew)),
            Meaning::HandlersFinished => {
                self.effects.asks_for_handlers = true;
                Done::plain(vec![])
            }
            Meaning::Register => {
                let links = called.arguments.iter().flat_map(|given| &given.links);
                let links: Vec<_> = links.copied().collect();
                if links.into_iter().any(|link| self.is_a_step(link)) {
                    return Done::plain(self.tell(place, REGISTERED));
                }
                Done::plain(vec![])
            }
            Meaning::NewSaga => {
                let key = self.key(called.key("saga"));
                Done::with(vec![], Link::Saga(key))
            }
            Meaning::NewMutex => {
                let key = self.key(called.key("mutex"));
                let is_free = Action::Learn(vec![name_of_mutex(key)]);
                Done::with(node(place, is_free), Link::Mutex(key))
            }
            Meaning::NotKnown(reason) => Done::with(vec![], Link::NotKnown(reason)),
        }
    }

    pub fn call_of_a_stub(&mut self, called: &Called, stub: Stub, key: usize) -> Done {
        let families = &self.project.families;
        let name = short_name(called);
        let child = (FrameId(key), 0, "child", 0);
        let begin = (FrameId(key), 0, "start", 0);
        let kind = OperationKind::ChildWorkflow;
        match call_of(stub, called.class, called.method, families) {
            CallOfAStub::Activity => {
                self.start(called, &name, OperationKind::Activity, ACTIVITY_FAILURE)
            }
            CallOfAStub::NexusOperation => {
                self.start(called, &name, OperationKind::Activity, NEXUS_FAILURE)
            }
            CallOfAStub::Message => {
                self.start(called, &name, OperationKind::Message, MESSAGE_FAILURE)
            }
            CallOfAStub::StartOfNexus => {
                let name = "the Nexus operation";
                self.start(called, name, OperationKind::Message, NEXUS_FAILURE)
            }
            CallOfAStub::ChildWorkflow => {
                let operation = self.operation(child, &name, kind, CHILD_FAILURE);
                self.start_operation(called.place, operation)
            }
            CallOfAStub::StartOfAChild => {
                let operation = self.operation(child, "the child workflow", kind, CHILD_FAILURE);
                let start = "the start of the child workflow";
                let begin = self.operation(begin, start, OperationKind::Message, CHILD_FAILURE);
                let ends_with_the_parent = node(called.place, Action::Start(operation));
                let mut block = self.one_of(called.place, vec![ends_with_the_parent, vec![]]);
                let done = self.start_operation(called.place, begin);
                block.extend(done.block);
                Done { block, ..done }
            }
            CallOfAStub::ResultOfAChild => {
                let operation = self.operation(child, "the child workflow", kind, CHILD_FAILURE);
                Done::with(vec![], Link::Operation(operation))
            }
            CallOfAStub::ExecutionOfAChild => {
                let start = "the start of the child workflow";
                let begin = self.operation(begin, start, OperationKind::Message, CHILD_FAILURE);
                Done::with(vec![], Link::Operation(begin))
            }
            CallOfAStub::ContinueAsNew => Done::plain(node(called.place, Action::ContinueAsNew)),
            CallOfAStub::Nothing => Done::plain(vec![]),
        }
    }

    fn start(&mut self, called: &Called, name: &str, kind: OperationKind, error: &str) -> Done {
        let operation = self.operation(called.key("operation"), name, kind, error);
        self.start_operation(called.place, operation)
    }

    fn operation(&mut self, key: Key, name: &str, kind: OperationKind, error: &str) -> OperationId {
        let error = self.errors.raise_failure(error);
        let number = self.operations.number(key, || Operation {
            name: name.to_string(),
            kind,
            error,
        });
        self.operations.rows[number].error = error;
        OperationId(number)
    }

    fn start_operation(&mut self, place: Place, operation: OperationId) -> Done {
        let block = node(place, Action::Start(operation));
        Done::with(block, Link::Operation(operation))
    }

    fn group(&mut self, called: &Called, kind: Kind) -> Done {
        let links = self.items(&called.argument(0));
        let number = self.groups.number(called.key("group"), || Group {
            kind,
            links: Links::new(),
        });
        self.groups.rows[number].links = links;
        Done::with(vec![], Link::Group(number))
    }

    fn until(&mut self, called: &Called, first: usize) -> Done {
        let mut condition = Condition::default();
        let mut block = vec![];
        let mut promises = Links::new();
        let mut functions = 0;
        for argument in called
            .arguments
            .iter()
            .filter(|given| given.position as usize >= first)
        {
            for link in argument.links.iter().copied() {
                match link {
                    Link::Function(..) => {
                        functions += 1;
                        let effects = self.reads_of(called, link);
                        condition.waits_for_handlers |= effects.asks_for_handlers;
                        condition.names.extend(effects.reads);
                    }
                    Link::Mutex(mutex) => {
                        functions += 1;
                        condition.names.insert(name_of_mutex(mutex));
                    }
                    Link::Plain => {}
                    link if link.is_a_promise() => {
                        promises.insert(link);
                    }
                    _ => condition.reason = Some(NO_CONDITION),
                }
            }
        }
        if condition.waits_for_handlers && !condition.names.is_empty() {
            condition.reason = Some(MIXED);
        }
        if first == 1 {
            let kind = OperationKind::Timer;
            let key = called.key("operation");
            let timer = self.operation(key, "the timer", kind, MESSAGE_FAILURE);
            block.extend(node(called.place, Action::Start(timer)));
            condition.timer = Some(timer);
            if !promises.is_empty() && functions == 0 {
                promises.insert(Link::Operation(timer));
                let number = self.groups.number(called.key("group"), || Group {
                    kind: Kind::Any,
                    links: Links::new(),
                });
                self.groups.rows[number].links = promises;
                return Done::with(block, Link::Group(number));
            }
            if condition.waits_for_handlers {
                condition.waits_for_handlers = false;
            }
        } else if !promises.is_empty() && functions == 0 && called.arguments.len() == 1 {
            return Done {
                block,
                links: promises,
            };
        }
        if !promises.is_empty() {
            condition.reason = Some(WITH_A_PROMISE);
        }
        let number = self
            .conditions
            .number(called.key("condition"), Condition::default);
        self.conditions.rows[number] = condition;
        Done::with(block, Link::Condition(number))
    }

    fn reads_of(&mut self, called: &Called, link: Link) -> Effects {
        let outer = std::mem::take(&mut self.effects);
        self.call_link(called.key("condition"), called.place, link, &[]);
        std::mem::replace(&mut self.effects, outer)
    }

    fn start_a_scope(&mut self, called: &Called, kind: ScopeKind, links: &Links) -> Done {
        let (body, returned) = self.body_of_a_scope(called, links, 0);
        self.scope_with(called, kind, body, &returned)
    }

    fn run_locked(&mut self, called: &Called) -> Done {
        let mutexes = called.argument(0);
        let mutexes = mutexes.iter().filter_map(|link| match link {
            Link::Mutex(mutex) => Some(name_of_mutex(*mutex)),
            _ => None,
        });
        let names: Vec<_> = mutexes.collect();
        let place = called.place;
        let (body, returned) = self.body_of_a_scope(called, &called.argument(1), 0);
        let guarded = tree::Try {
            body,
            catches: vec![],
            finally: node(place, Action::Write(names.clone())),
        };
        let wait = Action::WaitUntil {
            names: names.clone(),
            timer: None,
        };
        let body = [
            node(place, wait),
            node(place, Action::Write(names)),
            node(place, Action::Try(guarded)),
        ];
        self.scope_with(called, ScopeKind::Attached, body.concat(), &returned)
    }
}

fn short_name(called: &Called) -> String {
    let class = called.class.rsplit('\\').next().unwrap_or_default();
    let is_a_class = called.class.contains('\\') && !called.class.starts_with("Temporal\\");
    if is_a_class {
        format!("{class}::{}", called.method)
    } else {
        called.method.to_string()
    }
}
