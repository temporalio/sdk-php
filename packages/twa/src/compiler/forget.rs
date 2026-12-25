use super::blocks::Written;
use super::guesses::Answer;
use super::{Compiler, FORGOTTEN_BY_CONDITIONS, unsupported};
use crate::ast::{At, Expr};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::tla;
use std::rc::Rc;

pub(super) struct Call {
    pub(super) block: Option<String>,
    pub(super) gets_known_object: bool,
}

impl<'a> Compiler<'a> {
    pub(super) fn passed_to_unknown_code(&mut self, operands: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        self.note_call(operands, frame)?;

        self.opaque(operands, frame)
    }

    pub(super) fn note_call(&mut self, operands: &[&Expr], frame: &Rc<Frame>) -> Result<()> {
        let mut is_changeable = false;
        let mut gets_known_object = false;
        for operand in operands {
            let kind = self.types.of(operand, &frame.environment)?;
            is_changeable |= !kind.is_scalar();
            gets_known_object |= kind.may_hold_known_object();
        }
        self.leaks |= gets_known_object;
        if is_changeable {
            self.calls.push(Call { block: self.block.clone(), gets_known_object });
        }

        Ok(())
    }

    pub(super) fn unknown_call(&self, at: &At, expression: &Expr, frame: &Frame) -> Result<Error> {
        let (origin, action) = self.types.unknown_origin(expression, &frame.environment)?;
        Ok(Error::refused(at, format!("Unsupported call {origin}"), &action))
    }

    fn stale_after(&self, gets_known_object: bool) -> String {
        let stale = self.answers.values().filter(|answer| answer.reads.objects || gets_known_object && !answer.reads.properties.is_empty());

        tla::set(stale.map(|answer| tla::string(&answer.name)))
    }

    pub fn known_in_the_first_task(&self) -> String {
        let suggestions = self.answers.values().filter(|answer| answer.reads.suggests);

        tla::set(suggestions.map(|answer| format!("<<0, {}, TRUE>>", tla::string(&answer.name))))
    }

    pub fn forgotten_by_conditions(&self) -> String {
        self.stale_after(true)
    }

    pub fn check_unknown_writes(&self) -> Result<()> {
        match &self.unknown_write {
            Some(at) if self.leaks => unsupported(at, "write to an object that can be an object of the workflow"),
            _ => Ok(()),
        }
    }

    pub fn forget_answers(&mut self) {
        if !self.chooses {
            let field = format!(", forgets |-> {FORGOTTEN_BY_CONDITIONS}");
            for block in self.blocks.values_mut() {
                block.steps.iter_mut().chain(block.exit.iter_mut().map(|(_, value)| value)).for_each(|text| *text = text.replace(&field, ""));
            }
            return;
        }
        for (block, gets_known_object) in std::mem::take(&mut self.calls).into_iter().filter_map(|call| Some((call.block?, call.gets_known_object))) {
            let names = self.stale_after(gets_known_object);
            let forgets = &mut self.blocks[&block].forgets;
            if gets_known_object || forgets.is_none() {
                *forgets = Some(names);
            }
        }
        for write in &self.writes {
            let stale = |((routine, _), answer): &(&(usize, String), &Answer)| match &write.target {
                Written::Slot(slot) => *routine == write.routine && answer.reads.variables.contains(slot),
                Written::Property(name) => answer.reads.properties.contains(name),
            };
            let names: Vec<_> = self.answers.iter().filter(stale).map(|(_, answer)| tla::string(&answer.name)).collect();
            if !names.is_empty() {
                let step = &mut self.blocks[&write.block].steps[write.step];
                let (name, value) = step.split_once(" == ").unwrap_or_default();
                *step = format!("{name} == Forget({value}, {{{}}})", names.join(", "));
            }
        }
    }

    pub fn mark_unproven(&mut self) -> Vec<String> {
        let unproven = std::mem::take(&mut self.unproven);
        for (block, assumption) in &unproven {
            let names = block.as_ref().map_or_else(|| self.routines.iter().map(|routine| routine.entry.clone()).collect(), |name| vec![name.clone()]);
            for name in names {
                let block = &mut self.blocks[&name];
                block.append(&format!("Assume({}, {})", block.state, tla::string(assumption)));
            }
        }

        unproven.into_iter().map(|(_, assumption)| assumption).collect()
    }
}
