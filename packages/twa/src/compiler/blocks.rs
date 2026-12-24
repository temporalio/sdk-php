use super::{BLOCK_MARK, Compiler, NO_CATCH, position_key, unsupported};
use crate::ast::At;
use crate::error::Result;
use crate::routine::{Block, Frame, Link, Place};
use crate::tla;
use crate::types::Environment;
use crate::value::parse_value;
use serde_json::Value;
use std::rc::Rc;

pub(crate) const CANCEL_EXTERNAL: &str = "CancelExternalWorkflow";

pub(super) struct Write {
    pub(super) routine: usize,
    pub(super) block: String,
    pub(super) step: usize,
    pub(super) target: Written,
}

pub(super) enum Written {
    Slot(String),
    Property(String),
}

impl<'a> Compiler<'a> {
    pub(super) fn block_at(&mut self, environment: &Environment, at: &At) -> String {
        let label = self.label(environment, at);
        let mut name = label.clone();
        let number = self.block_numbers.entry(label.clone()).or_insert(2);
        while self.blocks.contains_key(&name) {
            name = format!("{label}_{number}");
            *number += 1;
        }
        self.blocks.insert(name.clone(), Block::new(name.clone()));

        name
    }

    pub(crate) fn next(&mut self, frame: &Frame, at: &At) -> String {
        self.block_at(&frame.environment, at)
    }

    pub(crate) fn state(&self) -> String {
        self.block.as_ref().map_or_else(|| "s".into(), |name| format!("{}{BLOCK_MARK}{name}{BLOCK_MARK}", self.blocks[name].state))
    }

    pub(super) fn writable(&mut self, at: &At) -> Result<&mut Block> {
        match &self.block {
            Some(name) if !self.pure => Ok(&mut self.blocks[name]),
            _ => unsupported(at, "effect in a condition"),
        }
    }

    pub(crate) fn step(&mut self, expression: &str, at: &At) -> Result<()> {
        self.writable(at)?;
        let expression = self.local(expression, at)?;
        let block = self.writable(at)?;
        let name = format!("s{}", block.steps.len() + 1);
        block.steps.push(format!("{name} == {expression}"));
        block.state = name;

        Ok(())
    }

    pub(crate) fn store(&mut self, place: &Place, value: &str, at: &At) -> Result<()> {
        self.step(&place.write(&self.state(), value), at)?;
        if place.is_own() {
            self.record_write(Written::Slot(place.slot.clone()));
        }

        Ok(())
    }

    pub(super) fn store_property(&mut self, owner: &str, name: &str, value: &str, at: &At) -> Result<()> {
        self.step(&format!("[{} EXCEPT !.heap[{owner}.object].{} = {value}]", self.state(), tla::identifier(name)), at)?;
        self.record_write(Written::Property(name.into()));

        Ok(())
    }

    fn record_write(&mut self, target: Written) {
        if let Some(block) = self.block.clone() {
            let step = self.blocks[&block].steps.len() - 1;
            self.writes.push(Write { routine: self.routine, block, step, target });
        }
    }

    pub(crate) fn load(&self, place: &Place) -> String {
        place.read(&self.state())
    }

    pub(crate) fn slot(&mut self, frame: &Frame, name: &str) -> Place {
        Place::new(self.routines[frame.routine].slot(name, None))
    }

    pub(super) fn finish(&mut self, kind: &str, fields: Vec<(&'static str, String)>, targets: &[&str], next: &str, at: &At) -> Result<()> {
        self.writable(at)?;
        let fields = fields.into_iter().map(|(name, value)| Ok((name, self.local(&value, at)?))).collect::<Result<Vec<_>>>()?;
        let block = self.writable(at)?;
        block.exit = vec![("do", tla::string(kind)), ("state", block.state.clone())];
        block.exit.extend(fields);
        block.targets = targets.iter().filter(|target| **target != NO_CATCH).map(ToString::to_string).collect();
        self.block = Some(next.into());

        Ok(())
    }

    pub(crate) fn jump(&mut self, target: &str, next: &str, at: &At) -> Result<()> {
        self.finish("jump", vec![("next", tla::string(target))], &[target], next, at)
    }

    pub(crate) fn branch(&mut self, condition: &str, then: &str, otherwise: &str, next: &str, at: &At) -> Result<()> {
        let target = format!("IF {condition} THEN {} ELSE {}", tla::string(then), tla::string(otherwise));

        self.finish("jump", vec![("next", target)], &[then, otherwise], next, at)
    }

    pub(crate) fn throw(&mut self, error: String, frame: &Frame, at: &At) -> Result<()> {
        let next = self.next(frame, at);
        let catch = self.catch.clone();

        self.finish("throw", vec![("value", error), ("catch", tla::string(&catch))], &[&catch], &next, at)
    }

    pub(crate) fn call(&mut self, name: &str, operation: Vec<(&'static str, String)>, frame: &Frame, at: &At) -> Result<String> {
        let into = self.slot(frame, "t");

        self.call_into(name, operation, &into, frame, at)
    }

    pub(super) fn call_into(&mut self, name: &str, mut operation: Vec<(&'static str, String)>, into: &Place, frame: &Frame, at: &At) -> Result<String> {
        self.writable(at)?;
        let next = self.next(frame, at);
        let catch = self.catch.clone();
        let command = match name {
            "activity" => Some("ExecuteActivity"),
            "localActivity" => Some("ExecuteLocalActivity"),
            "child" => Some("ExecuteChildWorkflow"),
            "nexus" => Some("ExecuteNexusOperation"),
            "signalChild" | "signalExternal" => Some("SignalExternalWorkflow"),
            "cancelExternal" => Some(CANCEL_EXTERNAL),
            "continueAsNew" => Some("ContinueAsNew"),
            "timer" | "awaitWithTimeout" => Some("NewTimer"),
            "sideEffect" => Some("SideEffect"),
            _ => None,
        };
        if name == "continueAsNew" {
            self.continuations += 1;
        }
        if let Some(command) = command {
            let sent = operation.iter().find(|(field, _)| *field == "name").map(|(_, value)| parse_value(value));
            self.locate(command, sent.as_ref().and_then(Value::as_str).unwrap_or_default(), at);
        }
        self.awaits |= matches!(name, "await" | "awaitWithTimeout");
        self.cleanups.extend(self.block.clone().filter(|_| self.in_cleanup).map(|block| (block, format!("{}:{}", at.file, at.line))));
        operation.insert(0, ("call", tla::string(name)));
        let fields = vec![
            ("operation", tla::record(&operation)),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("catch", tla::string(&catch)),
        ];
        self.finish("call", fields, &[&next, &catch], &next, at)?;

        Ok(self.load(into))
    }

    pub(crate) fn locate(&mut self, command: &str, name: &str, at: &At) {
        let key = position_key(command, name);
        let position = format!("{}:{}", at.file, at.line);
        if self.located.insert((key.clone(), position.clone())) {
            self.positions.entry(key).or_default().push(position);
        }
    }

    pub(super) fn place(&self, name: &str, frame: &Rc<Frame>) -> Option<Place> {
        if let Some(place) = frame.slots.borrow().get(name) {
            return Some(place.clone());
        }
        let is_shared = name == "this" || frame.environment.function.refers(name);
        let parent = frame.parent.as_ref().filter(|_| frame.link == Link::Inline && is_shared)?;

        self.place(name, parent)
    }

    pub(crate) fn fresh(&mut self, name: &str) -> String {
        self.bound += 1;

        format!("{name}{}", self.bound)
    }
}
