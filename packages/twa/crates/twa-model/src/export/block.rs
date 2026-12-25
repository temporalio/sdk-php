use super::frame::Frame;
use super::last::ends_a_block;
use super::names::{self, Variable};
use super::tree::{Ending, Tree};
use std::collections::BTreeSet;
use twa_ir::graph::{BlockId, End, Register};

impl Frame<'_> {
    pub fn tree(mut self, block: BlockId) -> Tree {
        let part = &self.body.routine.blocks[block];
        if let Some(error) = part.error {
            self.define(error, "s.scopes[c].error".into());
        }
        let (steps, last) = match part.steps.split_last() {
            Some((last, steps)) if ends_a_block(last) => (steps, Some(last)),
            _ => (part.steps.as_slice(), None),
        };
        steps.iter().for_each(|step| self.step(step));
        match (last, &part.end) {
            (None, End::Jump(next)) => self.go(*next),
            (None, End::Branch { condition, then, otherwise }) => match self.operand(condition).as_str() {
                "TRUE" => self.go(*then),
                "FALSE" => self.go(*otherwise),
                condition => {
                    let names = std::mem::take(&mut self.names);

                    Tree::choice(names, condition.into(), self.clone().go(*then), self.go(*otherwise))
                }
            },
            _ if self.body.is_condition => self.outcome(block, last),
            _ => self.leave(block, last),
        }
    }

    pub fn go(self, next: BlockId) -> Tree {
        if !self.body.layout.is_leader(next) {
            self.tree(next)
        } else if self.body.is_condition {
            let text = self.passed(next);

            self.record(text)
        } else {
            let ending = Ending::Jump { state: self.moved(&self.body.live(next)), next: self.block(next) };

            Tree { names: self.names, ending }
        }
    }

    pub fn record(self, text: String) -> Tree {
        Tree { names: self.names, ending: Ending::Record(text) }
    }

    pub fn block(&self, block: BlockId) -> String {
        names::text(self.body.block_name(block).as_bytes())
    }

    pub fn result(&self, register: Option<Register>, next: BlockId) -> Option<String> {
        let variable = register.map(Variable::Register).filter(|variable| self.body.live(next).contains(variable))?;

        Some(self.body.variable_name(variable))
    }

    pub fn after(&self, next: BlockId, handler: Option<BlockId>, into: Option<Register>) -> BTreeSet<Variable> {
        let mut live = self.body.live(next);
        if let Some(into) = into {
            live.remove(&Variable::Register(into));
        }
        live.extend(handler.into_iter().flat_map(|handler| self.body.live(handler)));

        live
    }

    pub fn moved(&self, live: &BTreeSet<Variable>) -> String {
        let changes: Vec<_> = self.changes(live).into_iter().map(|(name, value)| format!("!.scopes[c].vars.{name} = {value}")).collect();

        if changes.is_empty() { self.state.clone() } else { format!("[{} EXCEPT {}]", self.state, changes.join(", ")) }
    }
}
