use super::frame::{Entry, Frame, FrameId, Key};
use super::link::{Link, Links, Variable, plain};
use super::statements::{End, Inside};
use super::walker::{Done, Effects, Walker, node};
use crate::graph::{FunctionId, Reason};
use crate::model::tree::{Action, Block, Place};
use std::collections::BTreeMap;

const RECURSION: Reason = "the function calls itself";

pub struct Argument {
    pub position: u32,
    pub links: Links,
    pub variable: Option<Variable>,
    pub is_unpacked: bool,
}

pub struct Function {
    pub id: FunctionId,
    pub creator: Option<FrameId>,
    pub object: usize,
}

impl Walker<'_> {
    pub fn call_function(
        &mut self,
        at: Key,
        place: Place,
        function: &Function,
        arguments: &[Argument],
    ) -> Done {
        if !self.reach.is_a_step(function.id) {
            return self.call_aside(place, function, arguments);
        }
        let entry = Entry::Call {
            at,
            function: function.id,
            creator: function.creator,
        };
        let frame = self.enter(entry, function);
        let names = self.fill(frame, function, arguments);
        let mut block = node(place, Action::Write(names));
        if self.reach.is_a_generator(function.id) {
            return Done::with(block, Link::Generator(frame));
        }
        block.extend(self.run_inline(frame, place));
        let mut links = self.memory.get(&Variable::Returned(frame));
        if links.is_empty() {
            links = plain();
        }
        Done { block, links }
    }

    fn call_aside(&mut self, place: Place, function: &Function, arguments: &[Argument]) -> Done {
        let entry = Entry::Aside {
            function: function.id,
            object: function.object,
            creator: function.creator,
        };
        let frame = self.enter(entry, function);
        self.fill(frame, function, arguments);
        if !self.asides.contains_key(&frame) {
            self.asides.insert(frame, Effects::default());
            let outer = std::mem::take(&mut self.effects);
            self.run(frame, place, End::Task);
            let effects = std::mem::replace(&mut self.effects, outer);
            self.asides.insert(frame, effects);
        }
        let effects = self.asides[&frame].clone();
        self.effects.add(&effects);
        let mut links = self.memory.get(&Variable::Returned(frame));
        if links.is_empty() {
            links = plain();
        }
        let writes = effects.writes.into_iter().collect::<Vec<_>>();
        let block = if writes.is_empty() {
            vec![]
        } else {
            node(place, Action::Write(writes))
        };
        Done { block, links }
    }

    pub fn enter(&mut self, entry: Entry, function: &Function) -> FrameId {
        let number = self.frames.number(entry, || Frame {
            function: function.id,
            object: function.object,
            shared: BTreeMap::new(),
        });
        FrameId(number)
    }

    pub fn fill(
        &mut self,
        frame: FrameId,
        function: &Function,
        arguments: &[Argument],
    ) -> Vec<String> {
        let Some(tree) = self.project.tree(function.id) else {
            return vec![];
        };
        let mut names = vec![];
        for (index, parameter) in tree.parameters.iter().enumerate() {
            let position = index as u32;
            let given = arguments.iter().filter(|argument| {
                argument.position == position
                    || (argument.position < position && argument.is_unpacked)
                    || (argument.position > position && parameter.takes_the_rest)
            });
            let given: Vec<_> = given.collect();
            let variable = given.iter().find_map(|argument| argument.variable.clone());
            if let Some(variable) = variable.filter(|_| parameter.is_shared) {
                self.share(frame, &parameter.name, variable);
                continue;
            }
            let mut links: Links = given
                .iter()
                .flat_map(|given| &given.links)
                .copied()
                .collect();
            if given.is_empty() {
                links = plain();
            }
            let variable = Variable::Local(frame, parameter.name.clone());
            names.push(variable.to_string());
            self.memory.put(variable, &links);
        }
        if let Some(creator) = function.creator {
            for captured in &tree.captured {
                let name = crate::flow::Name::Local(captured.name.clone());
                let outer = self.variable(creator, &name);
                if captured.is_shared {
                    self.share(frame, &captured.name, outer);
                    continue;
                }
                let links = self.memory.get(&outer);
                let variable = Variable::Local(frame, captured.name.clone());
                names.push(variable.to_string());
                self.memory.put(variable, &links);
            }
        }
        names
    }

    fn share(&mut self, frame: FrameId, name: &str, variable: Variable) {
        let shared = &mut self.frames.rows[frame.0].shared;
        shared.insert(name.to_string(), variable);
    }

    pub fn run_inline(&mut self, frame: FrameId, place: Place) -> Block {
        let label = self.label();
        let mut block = self.run(frame, place, End::Label(label));
        block.extend(node(place, Action::Label(label)));
        block
    }

    pub fn run(&mut self, frame: FrameId, place: Place, end: End) -> Block {
        let function = self.frame(frame).function;
        if self.running.contains(&function) {
            return if self.reach.is_a_step(function) {
                self.tell(place, RECURSION)
            } else {
                vec![]
            };
        }
        let Some(tree) = self.project.tree(function) else {
            return vec![];
        };
        self.running.push(function);
        let mut inside = Inside {
            frame,
            end,
            exits: vec![],
            labels: BTreeMap::new(),
        };
        let block = self.steps(&mut inside, &tree.steps);
        self.running.pop();
        block
    }
}
