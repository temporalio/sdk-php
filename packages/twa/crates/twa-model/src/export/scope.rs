use super::frame::Frame;
use super::last::method;
use super::names::{self, Variable};
use super::own::{self, CUT, GUESS};
use super::tree::Tree;
use crate::sdk::{Form, Given};
use crate::table::fill;
use std::collections::BTreeSet;
use twa_ir::graph::{Block, BlockId, End, Instruction, Nothing, Operand, Register, Step};

impl Frame<'_> {
    pub fn leave(self, block: BlockId, last: Option<&Step<Nothing>>) -> Tree {
        let part = &self.body.routine.blocks[block];
        let text = match (last, &part.end) {
            (Some(last), end) => {
                let next = end.successors().first().copied();

                self.run(last, next, part.handler)
            }
            (None, End::Suspend { value, into, next, .. }) => self.suspend(value, *into, *next, part),
            (None, End::Return(value)) => self.give(value),
            (None, End::Throw(value)) => self.throw(value, part.handler),
            (None, _) => format!(
                "[do |-> \"cut\", state |-> {}, loop |-> {}]",
                self.state,
                names::text(format!("the code stops at {}", self.source(part.line)).as_bytes())
            ),
        };

        self.record(text)
    }

    fn run(&self, step: &Step<Nothing>, next: Option<BlockId>, handler: Option<BlockId>) -> String {
        let Instruction::Compute(_, operands) = &step.instruction else { unreachable!("a step that ends a block") };
        let operands = self.operands(operands);
        let Some(next) = next.filter(|_| !own::is(step, CUT)) else {
            return format!("[do |-> \"cut\", state |-> {}, loop |-> {}]", self.state, operands[0]);
        };
        let handler = handler.filter(|_| !own::is(step, GUESS));
        let state = self.moved(&self.after(next, handler, step.into));
        let into = names::text(self.result(step.into, next).unwrap_or_default().as_bytes());
        let next = self.block(next);
        match method(step).map(|method| method.form) {
            Some(Form::Command(operation)) => {
                let operation = operation(&Given { state: &self.state, forms: &self.model.forms, operands: &operands, place: self.place(step.line) });
                let catch = self.catch(handler);

                format!("[do |-> \"call\", state |-> {state}, operation |-> {operation}, next |-> {next}, into |-> {into}, catch |-> {catch}]")
            }
            Some(_) => format!("[do |-> \"main\", state |-> {state}, next |-> {next}]"),
            None => {
                let place = format!("[place |-> {}]", self.place(step.line));

                format!("[do |-> \"choose\", state |-> {state}, next |-> {next}, into |-> {into}, place |-> {place}] @@ Chosen({})", operands[0])
            }
        }
    }

    fn suspend(&self, value: &Operand, into: Register, next: BlockId, &Block { handler, line, .. }: &Block<Nothing>) -> String {
        format!(
            "[do |-> \"yield\", state |-> {}, next |-> {}, into |-> {}, catch |-> {}, assumption |-> {}] @@ Awaited({})",
            self.rested(&self.after(next, handler, Some(into))),
            self.block(next),
            names::text(self.result(Some(into), next).unwrap_or_default().as_bytes()),
            self.catch(handler),
            names::text(format!("the unknown value that the code waits for at {} is ready", self.source(line)).as_bytes()),
            self.operand(value),
        )
    }

    fn give(&self, value: &Operand) -> String {
        let value = if *value == Operand::ABSENT { "Null".into() } else { self.operand(value) };
        let given = if self.model.entries.contains(&self.body.context) { fill(self.model.forms.payload, &self.state, &[&value]) } else { value.clone() };

        format!("[do |-> \"return\", state |-> Ended({}, c)] @@ Returned({}, {value}, {given})", self.state, self.state)
    }

    fn throw(&self, value: &Operand, handler: Option<BlockId>) -> String {
        let state = match handler {
            Some(handler) => self.moved(&self.body.live(handler)),
            None => format!("Ended({}, c)", self.state),
        };

        format!("[do |-> \"throw\", state |-> {state}, value |-> {}, catch |-> {}]", self.operand(value), self.catch(handler))
    }

    fn catch(&self, handler: Option<BlockId>) -> String {
        handler.map_or_else(|| "\"\"".into(), |handler| self.block(handler))
    }

    fn rested(&self, live: &BTreeSet<Variable>) -> String {
        let changes = self.changes(live);
        let is_changed = |name: &String| changes.iter().any(|(changed, _)| changed == name);
        let names = live.intersection(&self.body.variables).map(|variable| self.body.variable_name(*variable));
        let kept: Vec<_> = names.filter(|name| !is_changed(name)).map(|name| format!("\"{name}\"")).collect();
        let kept = format!("Kept(s.scopes[c].vars, {{{}}})", kept.join(", "));
        let changes: Vec<_> = changes.into_iter().map(|(name, value)| format!("!.{name} = {value}")).collect();
        let variables = if changes.is_empty() { kept } else { format!("[{kept} EXCEPT {}]", changes.join(", ")) };

        format!("Rested({}, c, {variables})", self.state)
    }
}
