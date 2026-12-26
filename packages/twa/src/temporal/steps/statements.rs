use super::errors::NOT_KNOWN;
use super::frame::FrameId;
use super::link::{Link, Variable};
use super::walker::{TOO_LARGE, Walker, is_this, node};
use crate::flow::{self, Step, Throw, Value};
use crate::graph::Reason;
use crate::model::tree::{Action, Block, Catch, ErrorKind, LabelId, Place, Try};
use std::collections::BTreeMap;

const ANY_CLASS_OF_ERROR: Reason = "the class of the error is not known";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Task,
    Label(LabelId),
}

#[derive(Clone, Copy)]
pub enum Exit {
    Loop { next: LabelId },
    Switch { end: LabelId },
}

pub struct Inside {
    pub frame: FrameId,
    pub end: End,
    pub exits: Vec<Exit>,
    pub labels: BTreeMap<String, LabelId>,
}

impl<'p> Walker<'p> {
    pub fn steps(&mut self, inside: &mut Inside, steps: &'p [Step]) -> Block {
        let mut block = vec![];
        for step in steps {
            self.size += 1;
            let place = self.place(inside.frame, step.line);
            if self.is_full() {
                if self
                    .not_known
                    .iter()
                    .all(|(_, reason)| *reason != TOO_LARGE)
                {
                    block.extend(self.tell(place, TOO_LARGE));
                }
                return block;
            }
            block.extend(self.step(inside, place, &step.action));
        }
        block
    }

    fn step(&mut self, inside: &mut Inside, place: Place, action: &'p flow::Action) -> Block {
        match action {
            flow::Action::Call(call) => self.call(inside.frame, place, call),
            flow::Action::Yield(wait) => self.give(inside.frame, place, wait),
            flow::Action::Write(write) => self.write(inside.frame, place, write),
            flow::Action::Choice(choice) => self.choice(inside, place, choice),
            flow::Action::Switch(cases) => self.switch(inside, place, cases),
            flow::Action::Loop(repeat) => self.repeat(inside, place, repeat),
            flow::Action::Try(attempt) => self.attempt(inside, place, attempt),
            flow::Action::Return { value, reads } => {
                let names = self.names_read(inside.frame, reads);
                self.effects.reads.extend(names);
                self.finish(inside, place, value)
            }
            flow::Action::Throw(thrown) => self.throw(place, thrown),
            flow::Action::Break(levels) => self.leave(inside, place, *levels, false),
            flow::Action::Continue(levels) => self.leave(inside, place, *levels, true),
            flow::Action::Label(name) => {
                let label = self.named_label(inside, name);
                node(place, Action::Label(label))
            }
            flow::Action::Jump(name) => {
                let label = self.named_label(inside, name);
                node(place, Action::Jump(label))
            }
            flow::Action::NotKnown(reason) => {
                if self.reach.is_a_step(self.frame(inside.frame).function) {
                    self.tell(place, reason)
                } else {
                    vec![]
                }
            }
        }
    }

    fn named_label(&mut self, inside: &mut Inside, name: &str) -> LabelId {
        let next = self.label();
        *inside.labels.entry(name.to_string()).or_insert(next)
    }

    fn finish(&mut self, inside: &Inside, place: Place, value: &Value) -> Block {
        let links = self.value(inside.frame, value);
        self.memory.put(Variable::Returned(inside.frame), &links);
        match inside.end {
            End::Label(label) => node(place, Action::Jump(label)),
            End::Task => {
                let function = self.frame(inside.frame).function;
                if !self.reach.is_a_step(function) {
                    return node(place, Action::Return);
                }
                let (mut block, result) = if self.reach.is_a_generator(function) {
                    (vec![], links)
                } else {
                    self.run_a_returned_generator(place, &links)
                };
                self.memory.put(Variable::Returned(inside.frame), &result);
                block.extend(self.wait_for_a_returned_promise(place, &result));
                block.extend(node(place, Action::Return));
                block
            }
        }
    }

    fn leave(&mut self, inside: &Inside, place: Place, levels: u32, goes_on: bool) -> Block {
        let levels = levels.max(1) as usize;
        let around = inside.exits.iter().rev().take(levels);
        let around: Vec<_> = around.collect();
        let loops = around.iter();
        let loops = loops
            .filter(|exit| matches!(exit, Exit::Loop { .. }))
            .count();
        let action = match around.last() {
            Some(Exit::Loop { next }) if goes_on => Action::Jump(*next),
            Some(Exit::Loop { .. }) => Action::Break(loops),
            Some(Exit::Switch { end }) => Action::Jump(*end),
            None => Action::Return,
        };
        node(place, action)
    }

    fn write(&mut self, frame: FrameId, place: Place, write: &flow::Write) -> Block {
        self.read_values(frame, &write.value);
        if is_this(&write.name) {
            return vec![];
        }
        let variable = self.variable(frame, &write.name);
        let links = self.value(frame, &write.value);
        let name = variable.to_string();
        if variable.is_seen_by_others() {
            self.effects.writes.insert(name.clone());
        }
        self.memory.put(variable, &links);
        if !write.adds && self.is_a_new_value(frame, &write.value) {
            node(place, Action::Learn(vec![name]))
        } else {
            node(place, Action::Write(vec![name]))
        }
    }

    fn is_a_new_value(&self, frame: FrameId, value: &Value) -> bool {
        match value {
            Value::Yield(number) => self.new_values.contains(&(frame, *number)),
            Value::Item(list) => self.is_a_new_value(frame, list),
            _ => false,
        }
    }

    pub fn read_values(&mut self, frame: FrameId, value: &Value) {
        if let Some(name) = value.root().filter(|name| !is_this(name)) {
            let name = self.variable(frame, name).to_string();
            self.effects.reads.insert(name);
        }
    }

    fn attempt(&mut self, inside: &mut Inside, place: Place, attempt: &'p flow::Try) -> Block {
        let classes = attempt.catches.iter();
        let classes = classes.map(|catch| catch.classes.clone()).collect();
        self.guards.push(classes);
        let body = self.steps(inside, &attempt.body);
        self.guards.pop();
        let mut catches = vec![];
        for catch in &attempt.catches {
            let kinds = self.errors.catch(&catch.classes);
            let mut body = vec![];
            if let Some(name) = &catch.name {
                let variable = self.variable(inside.frame, name);
                let place = self.place(inside.frame, catch.line);
                body = node(place, Action::Learn(vec![variable.to_string()]));
                self.memory.put(variable, &super::link::plain());
            }
            body.extend(self.steps(inside, &catch.body));
            catches.push(Catch { kinds, body });
        }
        let finally = self.steps(inside, &attempt.last);
        let attempt = Try {
            body,
            catches,
            finally,
        };
        node(place, Action::Try(attempt))
    }

    fn throw(&mut self, place: Place, thrown: &Throw) -> Block {
        match thrown {
            Throw::Caught(0) => node(place, Action::ThrowAgain),
            Throw::New(classes) => {
                let ways = classes.iter().map(|class| self.throw_class(place, class));
                let ways = ways.collect();
                self.one_of(place, ways)
            }
            Throw::Caught(_) | Throw::NotKnown => self.throw_class(place, NOT_KNOWN),
        }
    }

    fn throw_class(&mut self, place: Place, class: &str) -> Block {
        let guards = self.guards.iter().rev();
        let mut answers = guards.flatten();
        let mut is_caught = Some(false);
        for classes in answers.by_ref() {
            match self.errors.takes(classes, class) {
                Some(true) => {
                    is_caught = Some(true);
                    break;
                }
                None => {
                    is_caught = None;
                    break;
                }
                Some(false) => {}
            }
        }
        if is_caught == Some(false) && self.errors.is_an_error_of_php(class) {
            return node(place, Action::Loop(vec![]));
        }
        let mut block = vec![];
        if is_caught.is_none() && self.is_running_a_step() {
            block = self.tell(place, ANY_CLASS_OF_ERROR);
        }
        let kind: ErrorKind = self.errors.raise(class);
        block.extend(node(place, Action::Throw(kind)));
        block
    }

    pub fn is_running_a_step(&self) -> bool {
        let function = self.running.last();
        function.is_some_and(|function| self.reach.is_a_step(*function))
    }

    pub fn functions_in(&self, links: &super::link::Links) -> Vec<Link> {
        let links = links.iter().copied();
        links
            .filter(|link| matches!(link, Link::Function(..)))
            .collect()
    }
}
