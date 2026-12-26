use super::errors::EACH_ONE_FAILED;
use super::frame::{FrameId, Key};
use super::link::{Link, Links, Variable, plain};
use super::statements::End;
use super::walker::{Kind, Walker, node};
use crate::flow::Yield;
use crate::graph::Reason;
use crate::model::tree::{Action, Block, Mode, OperationId, Place, ScopeId, ScopeKind};

const NO_VALUE: Reason = "the code gives no value to this name";
const RACE: Reason = "the code waits for one of some scopes or conditions";

impl Walker<'_> {
    pub fn give(&mut self, frame: FrameId, place: Place, given: &Yield) -> Block {
        self.read_values(frame, &given.value);
        let links = self.value(frame, &given.value);
        let at = (frame, given.number);
        let (mut block, result) = if given.is_from {
            self.go_through(place, &links)
        } else {
            self.wait(at, place, &links)
        };
        self.memory
            .put(Variable::Yield(frame, given.number), &result);
        if is_new(&links) {
            self.new_values.insert((frame, given.number));
            let name = self.name_of_yield(frame, given.number);
            block.extend(node(place, Action::Learn(vec![name])));
        }
        block
    }

    fn go_through(&mut self, place: Place, links: &Links) -> (Block, Links) {
        let mut ways = vec![];
        let mut result = Links::new();
        for link in links {
            if let Link::Generator(frame) = link {
                ways.push(self.run_inline(*frame, place));
                result.extend(self.memory.get(&Variable::Returned(*frame)));
            }
        }
        if ways.is_empty() {
            return (self.wait_for_each(place, links), plain());
        }
        if result.is_empty() {
            result = plain();
        }
        (self.one_of(place, ways), result)
    }

    fn wait(&mut self, at: (FrameId, u32), place: Place, links: &Links) -> (Block, Links) {
        let mut result = Links::new();
        let mut ways = vec![];
        for (index, link) in links.iter().enumerate() {
            match link {
                Link::Generator(frame) => {
                    let scope = self.scope((at.0, at.1, "generator", index));
                    let body = self.run(*frame, place, End::Task);
                    let mut way = fork(place, scope, ScopeKind::Attached, body);
                    way.extend(node(place, Action::WaitForScope(scope)));
                    ways.push(way);
                    result.extend(self.memory.get(&Variable::Returned(*frame)));
                }
                Link::Scope(scope) => {
                    result.extend(self.memory.get(&Variable::Scope(*scope)));
                }
                Link::Plain | Link::Object(_) | Link::Function(..) | Link::Stub(..) => {
                    result.insert(*link);
                }
                _ => {
                    result.insert(Link::Plain);
                }
            }
        }
        if result.is_empty() {
            result = plain();
        }
        let conditions = links.iter();
        let conditions = conditions.filter(|link| matches!(link, Link::Condition(_)));
        for condition in conditions {
            ways.push(self.wait_for(place, *condition));
        }
        let others = links.iter().copied();
        let others = others.filter(|link| !matches!(link, Link::Condition(_) | Link::Generator(_)));
        let others = others.collect::<Links>();
        let is_a_wait = others.iter().any(|link| link.is_a_promise());
        if is_a_wait
            || ways.is_empty()
            || others.iter().any(|link| matches!(link, Link::NotKnown(_)))
        {
            ways.push(self.wait_for_each(place, &others));
        }
        (self.one_of(place, ways), result)
    }

    pub fn wait_for_each(&mut self, place: Place, links: &Links) -> Block {
        if links.is_empty() {
            return self.tell(place, NO_VALUE);
        }
        let operations = operations(links);
        let mut block = vec![];
        if !operations.is_empty() {
            block.extend(node(place, Action::Wait(Mode::All, operations)));
        }
        for link in links {
            block.extend(self.wait_for(place, *link));
        }
        block
    }

    fn wait_for(&mut self, place: Place, link: Link) -> Block {
        match link {
            Link::Scope(scope) => node(place, Action::WaitForScope(scope)),
            Link::Condition(number) => self.wait_for_condition(place, number),
            Link::Group(number) => self.wait_for_group(place, number),
            Link::NotKnown(reason) => self.tell(place, reason),
            Link::Mutex(mutex) => {
                let names = vec![name_of_mutex(mutex)];
                node(place, Action::WaitUntil { names, timer: None })
            }
            _ => vec![],
        }
    }

    fn wait_for_condition(&mut self, place: Place, number: usize) -> Block {
        let condition = self.conditions.rows[number].clone();
        if let Some(reason) = condition.reason {
            return self.tell(place, reason);
        }
        if condition.waits_for_handlers {
            return node(place, Action::WaitForHandlers);
        }
        let names: Vec<_> = condition.names.into_iter().collect();
        let timer = condition.timer;
        let mut block = node(place, Action::WaitUntil { names, timer });
        if let Some(mutex) = condition.locks {
            let names = vec![name_of_mutex(mutex)];
            block.extend(node(place, Action::Write(names)));
        }
        block
    }

    fn wait_for_group(&mut self, place: Place, number: usize) -> Block {
        let (kind, links) = {
            let group = &self.groups.rows[number];
            (group.kind, group.links.clone())
        };
        if kind == Kind::All {
            return self.wait_for_each(place, &links);
        }
        let is_simple = |link: &Link| matches!(link, Link::Operation(_) | Link::Plain);
        if !links.iter().all(is_simple) {
            return self.tell(place, RACE);
        }
        let mode = match kind {
            Kind::Any => Mode::Any(self.errors.raise_failure(EACH_ONE_FAILED)),
            _ => Mode::First,
        };
        node(place, Action::Wait(mode, operations(&links)))
    }

    pub fn run_a_returned_generator(&mut self, place: Place, links: &Links) -> (Block, Links) {
        let generators = links.iter().copied();
        let generators = generators.filter(|link| matches!(link, Link::Generator(_)));
        let generators: Links = generators.collect();
        if generators.is_empty() {
            return (vec![], links.clone());
        }
        self.go_through(place, &generators)
    }

    pub fn wait_for_a_returned_promise(&mut self, place: Place, links: &Links) -> Block {
        let promises = links.iter().copied().filter(|link| link.is_a_promise());
        let promises: Links = promises.collect();
        if promises.is_empty() {
            vec![]
        } else {
            self.wait_for_each(place, &promises)
        }
    }

    pub fn scope(&mut self, key: Key) -> ScopeId {
        ScopeId(self.scopes.number(key, || ()))
    }
}

pub fn fork(place: Place, scope: ScopeId, kind: ScopeKind, body: Block) -> Block {
    let fork = Action::Fork { scope, kind, body };
    node(place, fork)
}

fn is_new(links: &Links) -> bool {
    let mut links = links.iter();
    links.any(|link| {
        matches!(
            link,
            Link::Operation(_) | Link::Condition(_) | Link::Group(_)
        )
    })
}

fn operations(links: &Links) -> Vec<OperationId> {
    let links = links.iter();
    let operations = links.filter_map(|link| match link {
        Link::Operation(operation) => Some(*operation),
        _ => None,
    });
    operations.collect()
}

pub fn name_of_mutex(mutex: usize) -> String {
    format!("mutex {mutex}")
}
