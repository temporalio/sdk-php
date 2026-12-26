use super::calls::Called;
use super::functions::Argument;
use super::link::{Link, Links, Variable, plain};
use super::waits::{fork, name_of_mutex};
use super::walker::{Condition, Done, Walker, node};
use crate::graph::Reason;
use crate::model::tree::{self, Action, Block, Catch, OperationKind, Place, ScopeKind, Try};

const CANCELLED_OPERATION: Reason = "the code cancels one operation";
const NO_COMPENSATION: Reason = "a compensation of the saga is not known";
const ON_A_CANCEL: Reason = "the code runs steps when the scope is cancelled";
const ANY_ERROR: &str = "Throwable";

impl Walker<'_> {
    pub fn call_of_an_object(&mut self, called: &Called, object: &Links) -> Option<Done> {
        if called.is_a_call_of_a_value() {
            return Some(self.call_a_value(called, object));
        }
        let mut found = Links::new();
        let mut ways = vec![];
        for link in object.iter().copied() {
            let done = match link {
                Link::Stub(stub, key) => self.call_of_a_stub(called, stub, key),
                Link::Saga(saga) => self.call_of_a_saga(called, saga),
                Link::Mutex(mutex) => self.call_of_a_mutex(called, mutex),
                _ => continue,
            };
            found.extend(done.links);
            ways.push(done.block);
        }
        if !ways.is_empty() {
            let block = self.one_of(called.place, ways);
            return Some(Done {
                block,
                links: found,
            });
        }
        let promises = object.iter().copied().filter(|link| link.is_a_promise());
        let promises: Links = promises.collect();
        if promises.is_empty() {
            return None;
        }
        Some(self.call_of_a_promise(called, &promises))
    }

    fn call_of_a_promise(&mut self, called: &Called, promises: &Links) -> Done {
        let first = called.argument(0);
        let nothing = Links::new();
        match called.method {
            "then" => self.then(called, promises, [&first, &called.argument(1), &nothing]),
            "catch" | "otherwise" => self.then(called, promises, [&nothing, &first, &nothing]),
            "finally" | "always" => self.then(called, promises, [&nothing, &nothing, &first]),
            "cancel" => Done::plain(self.cancel(called.place, promises)),
            "onCancel" | "onClose" => {
                let links = promises.clone();
                let functions = self.functions_in(&first);
                let has_steps = functions.iter().any(|link| self.is_a_step(*link));
                let block = if has_steps {
                    self.tell(called.place, ON_A_CANCEL)
                } else {
                    vec![]
                };
                Done { block, links }
            }
            "promise" => Done {
                block: vec![],
                links: promises.clone(),
            },
            _ => Done::plain(vec![]),
        }
    }

    fn cancel(&mut self, place: Place, promises: &Links) -> Block {
        let mut block = vec![];
        for link in promises {
            match link {
                Link::Scope(scope) => block.extend(node(place, Action::CancelScope(*scope))),
                Link::Operation(operation)
                    if self.operations.rows[operation.0].kind == OperationKind::Timer => {}
                Link::Condition(_) => {}
                _ => block.extend(self.tell(place, CANCELLED_OPERATION)),
            }
        }
        block
    }

    fn then(&mut self, called: &Called, promises: &Links, functions: [&Links; 3]) -> Done {
        let place = called.place;
        let [on_success, on_error, at_last] = functions;
        let all = functions.iter().flat_map(|links| self.functions_in(links));
        let has_steps = all
            .collect::<Vec<_>>()
            .into_iter()
            .any(|link| self.is_a_step(link));
        let (success, mut returned) = self.reaction(called, on_success, "on success");
        let (error, of_error) = self.reaction(called, on_error, "on error");
        let (last, _) = self.reaction(called, at_last, "at last");
        let has_a_catch = !self.functions_in(on_error).is_empty();
        let has_no_effect = success.is_empty() && last.is_empty();
        if !has_steps && !has_a_catch && has_no_effect {
            returned.extend(promises);
            return Done {
                block: vec![],
                links: returned,
            };
        }
        let mut body = self.wait_for_each(place, promises);
        if has_a_catch {
            let kinds = self.errors.catch(&[ANY_ERROR.to_string()]);
            let error = [error, node(place, Action::Return)].concat();
            let attempt = Try {
                body,
                catches: vec![Catch { kinds, body: error }],
                finally: vec![],
            };
            body = node(place, Action::Try(attempt));
        }
        body.extend(success);
        if !last.is_empty() {
            let attempt = Try {
                body,
                catches: vec![],
                finally: last,
            };
            body = node(place, Action::Try(attempt));
        }
        returned.extend(of_error);
        self.scope_with(called, ScopeKind::Reaction, body, &returned)
    }

    fn reaction(
        &mut self,
        called: &Called,
        functions: &Links,
        part: &'static str,
    ) -> (Block, Links) {
        let given = [Argument {
            position: 0,
            links: plain(),
            variable: None,
            is_unpacked: false,
        }];
        let mut ways = vec![];
        let mut returned = Links::new();
        for link in self.functions_in(functions) {
            let done = self.call_link(called.key(part), called.place, link, &given);
            let mut way = done.block;
            way.extend(self.wait_for_a_returned_promise(called.place, &done.links));
            ways.push(way);
            returned.extend(done.links);
        }
        (self.one_of(called.place, ways), returned)
    }

    pub fn body_of_a_scope(
        &mut self,
        called: &Called,
        functions: &Links,
        number: usize,
    ) -> (Block, Links) {
        let mut ways = vec![];
        let mut returned = Links::new();
        let functions = functions.iter().copied();
        let functions: Vec<_> = functions.filter(|link| *link != Link::Plain).collect();
        for link in functions {
            let at = called.numbered_key("body", number);
            let done = self.call_link(at, called.place, link, &[]);
            let (body, links) = self.run_a_returned_generator(called.place, &done.links);
            let last = self.wait_for_a_returned_promise(called.place, &links);
            ways.push([done.block, body, last].concat());
            returned.extend(links);
        }
        (self.one_of(called.place, ways), returned)
    }

    pub fn scope_with(
        &mut self,
        called: &Called,
        kind: ScopeKind,
        body: Block,
        returned: &Links,
    ) -> Done {
        let scope = self.scope(called.key("scope"));
        self.memory.put(Variable::Scope(scope), returned);
        let block = fork(called.place, scope, kind, body);
        Done::with(block, Link::Scope(scope))
    }

    fn call_of_a_saga(&mut self, called: &Called, saga: usize) -> Done {
        let compensations = Variable::Compensations(saga);
        let name = compensations.to_string();
        match called.method {
            "addCompensation" => {
                self.memory.put(compensations, &called.argument(0));
                Done::plain(node(called.place, Action::Write(vec![name])))
            }
            "compensate" => {
                let mut body = vec![];
                let added = self.memory.get(&compensations);
                for (index, link) in added.into_iter().rev().enumerate() {
                    if link == Link::Plain {
                        continue;
                    }
                    let step = self.compensation(called, link, index);
                    let condition = tree::Condition {
                        key: format!("{name}: {index}"),
                        names: vec![name.clone()],
                    };
                    let choice = Action::Choice {
                        condition,
                        branches: vec![step, vec![]],
                    };
                    body.extend(node(called.place, choice));
                }
                self.scope_with(called, ScopeKind::Detached, body, &plain())
            }
            _ => Done::with(vec![], Link::Saga(saga)),
        }
    }

    fn compensation(&mut self, called: &Called, link: Link, index: usize) -> Block {
        if !matches!(link, Link::Function(..)) {
            return self.tell(called.place, NO_COMPENSATION);
        }
        let (body, _) = self.body_of_a_scope(called, &Links::from([link]), index);
        let scope = self.scope(called.numbered_key("compensation", index));
        let mut block = fork(called.place, scope, ScopeKind::Detached, body);
        block.extend(node(called.place, Action::WaitForScope(scope)));
        block
    }

    fn call_of_a_mutex(&mut self, called: &Called, mutex: usize) -> Done {
        let names = vec![name_of_mutex(mutex)];
        match called.method {
            "lock" => {
                let key = called.key("condition");
                let number = self.conditions.number(key, Condition::default);
                self.conditions.rows[number] = Condition {
                    names: names.into_iter().collect(),
                    locks: Some(mutex),
                    ..Condition::default()
                };
                Done::with(vec![], Link::Condition(number))
            }
            "unlock" | "tryLock" => Done::plain(node(called.place, Action::Write(names))),
            _ => Done::plain(vec![]),
        }
    }
}
