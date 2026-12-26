use super::frame::FrameId;
use super::link::{Link, Variable};
use super::statements::{Exit, Inside};
use super::walker::{Walker, node};
use crate::flow::{Case, Check, Choice, Kind, Loop, Name, Question, Reads, Test};
use crate::model::tree::{self, Action, Block, LabelId, Place};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Default)]
struct Exits {
    when_true: Option<LabelId>,
    when_false: Option<LabelId>,
}

impl<'p> Walker<'p> {
    pub fn choice(&mut self, inside: &mut Inside, place: Place, choice: &'p Choice) -> Block {
        let (otherwise, end) = (self.label(), self.label());
        let exits = Exits {
            when_false: Some(otherwise),
            ..Exits::default()
        };
        let mut block = self.test(inside, place, &choice.test, exits);
        block.extend(self.steps(inside, &choice.then));
        if choice.otherwise.is_empty() {
            block.extend(node(place, Action::Label(otherwise)));
            return block;
        }
        block.extend(node(place, Action::Jump(end)));
        block.extend(node(place, Action::Label(otherwise)));
        block.extend(self.steps(inside, &choice.otherwise));
        block.extend(node(place, Action::Label(end)));
        block
    }

    pub fn switch(&mut self, inside: &mut Inside, place: Place, cases: &'p [Case]) -> Block {
        let end = self.label();
        let labels: Vec<_> = cases.iter().map(|_| self.label()).collect();
        let mut block = vec![];
        let mut default = end;
        for (case, label) in cases.iter().zip(&labels) {
            let Some(check) = &case.check else {
                default = *label;
                continue;
            };
            let exits = Exits {
                when_true: Some(*label),
                ..Exits::default()
            };
            block.extend(self.check(inside, case.line, check, exits));
        }
        block.extend(node(place, Action::Jump(default)));
        inside.exits.push(Exit::Switch { end });
        for (case, label) in cases.iter().zip(&labels) {
            let place = self.place(inside.frame, case.line);
            block.extend(node(place, Action::Label(*label)));
            block.extend(self.steps(inside, &case.body));
        }
        inside.exits.pop();
        block.extend(node(place, Action::Label(end)));
        block
    }

    pub fn repeat(&mut self, inside: &mut Inside, place: Place, repeat: &'p Loop) -> Block {
        let next = self.label();
        inside.exits.push(Exit::Loop { next });
        let body = self.steps(inside, &repeat.body);
        inside.exits.pop();
        let mut last = node(place, Action::Label(next));
        last.extend(self.steps(inside, &repeat.next));
        match &repeat.kind {
            Kind::Endless => node(place, Action::Loop([body, last].concat())),
            Kind::While(check) => {
                let check = self.check_of_a_loop(inside, place, check);
                node(place, Action::Loop([check, body, last].concat()))
            }
            Kind::DoWhile(check) => {
                let check = self.check_of_a_loop(inside, place, check);
                node(place, Action::Loop([body, last, check].concat()))
            }
            Kind::Each(check) => {
                let steps = self.steps(inside, &check.steps);
                let body = [body, last].concat();
                let condition = match &check.test {
                    Test::Ask(question) => self.condition(inside.frame, question),
                    _ => tree::Condition {
                        key: format!("{}:{}", inside.frame.0, place.0),
                        names: vec![],
                    },
                };
                let first = if self.has_an_item(inside.frame, &check.test) {
                    body.clone()
                } else {
                    vec![]
                };
                let each = node(place, Action::Each { condition, body });
                if first.is_empty() {
                    return [steps, each].concat();
                }
                self.at_least_once(place, steps, first, each)
            }
        }
    }

    fn at_least_once(&mut self, place: Place, steps: Block, first: Block, each: Block) -> Block {
        let Some(Action::Each { condition, body }) =
            each.into_iter().next().map(|each| each.action)
        else {
            return first;
        };
        let end = Action::Choice {
            condition: tree::Condition {
                key: format!("again {}", condition.key),
                names: vec![],
            },
            branches: vec![vec![], node(place, Action::Break(1))],
        };
        let body = [body, node(place, end)].concat();
        [steps, node(place, Action::Loop(body))].concat()
    }

    fn has_an_item(&self, frame: FrameId, test: &Test) -> bool {
        let Test::Ask(question) = test else {
            return false;
        };
        let names = question.reads.names.iter();
        let mut links = names.flat_map(|name| self.memory.get(&self.variable(frame, name)));
        links.any(Link::is_a_promise)
    }

    fn check_of_a_loop(&mut self, inside: &mut Inside, place: Place, check: &'p Check) -> Block {
        let (out, on) = (self.label(), self.label());
        let mut block = self.steps(inside, &check.steps);
        let exits = Exits {
            when_true: Some(on),
            when_false: Some(out),
        };
        block.extend(self.test(inside, place, &check.test, exits));
        block.extend(node(place, Action::Label(out)));
        block.extend(node(place, Action::Break(1)));
        block.extend(node(place, Action::Label(on)));
        block
    }

    fn check(&mut self, inside: &mut Inside, line: u32, check: &'p Check, exits: Exits) -> Block {
        let place = self.place(inside.frame, line);
        let mut block = self.steps(inside, &check.steps);
        block.extend(self.test(inside, place, &check.test, exits));
        block
    }

    fn test(&mut self, inside: &mut Inside, place: Place, test: &'p Test, exits: Exits) -> Block {
        let (first, second, first_exits) = match test {
            Test::Ask(question) => return self.ask(inside, place, question, exits),
            Test::Both(first, second) => (first, second, exits.when_false),
            Test::Either(first, second) => (first, second, exits.when_true),
        };
        let skip = self.label();
        let target = Some(first_exits.unwrap_or(skip));
        let first_exits = match test {
            Test::Both(..) => Exits {
                when_true: None,
                when_false: target,
            },
            _ => Exits {
                when_true: target,
                when_false: None,
            },
        };
        let mut block = self.test(inside, place, first, first_exits);
        block.extend(self.steps(inside, &second.steps));
        block.extend(self.test(inside, place, &second.test, exits));
        block.extend(node(place, Action::Label(skip)));
        block
    }

    fn ask(&mut self, inside: &Inside, place: Place, question: &Question, exits: Exits) -> Block {
        let condition = self.condition(inside.frame, question);
        let jump =
            |label: Option<LabelId>| label.map_or(vec![], |label| node(place, Action::Jump(label)));
        let (when_true, when_false) = (jump(exits.when_true), jump(exits.when_false));
        let branches = if question.answer {
            vec![when_true, when_false]
        } else {
            vec![when_false, when_true]
        };
        node(
            place,
            Action::Choice {
                condition,
                branches,
            },
        )
    }

    fn condition(&mut self, frame: FrameId, question: &Question) -> tree::Condition {
        let names = self.names_read(frame, &question.reads);
        self.effects.reads.extend(names.iter().cloned());
        let mut own = question.reads.names.iter();
        let is_of_the_frame = !question.reads.calls.is_empty()
            || own.any(|name| matches!(name, Name::Local(_) | Name::Made(_)));
        let owner = if is_of_the_frame {
            format!("{}", frame.0)
        } else {
            format!("object {}", self.frame(frame).object)
        };
        tree::Condition {
            key: format!("{owner}: {}", question.key),
            names: names.into_iter().collect(),
        }
    }

    pub fn names_read(&self, frame: FrameId, reads: &Reads) -> BTreeSet<String> {
        let names = reads.names.iter();
        let names = names.map(|name| self.variable(frame, name).to_string());
        let calls = reads.calls.iter();
        let calls = calls.filter_map(|call| self.reads_of_calls.get(&(frame, *call)));
        names.chain(calls.flatten().cloned()).collect()
    }

    pub fn one_of(&mut self, place: Place, mut ways: Vec<Block>) -> Block {
        if ways.len() < 2 {
            return ways.pop().unwrap_or_default();
        }
        let key = format!("one way of {}", self.label().0);
        let condition = tree::Condition {
            key: key.clone(),
            names: vec![key.clone()],
        };
        let choice = Action::Choice {
            condition,
            branches: ways,
        };
        [node(place, Action::Write(vec![key])), node(place, choice)].concat()
    }

    pub fn name_of_yield(&self, frame: FrameId, number: u32) -> String {
        Variable::Yield(frame, number).to_string()
    }
}
