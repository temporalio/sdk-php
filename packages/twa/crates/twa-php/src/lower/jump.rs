use super::Builder;
use crate::language::Operator;
use crate::late::{Instruction, Place};
use twa_ir::graph::{BlockId, End, Line, Name, Operand, Register};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Loop { exit: BlockId, next: BlockId, iterator: Option<Register>, handler: Option<BlockId> },
    Switch { exit: BlockId },
    Finally(usize),
    Cleanup,
}

pub struct Final {
    pub entry: BlockId,
    pub dispatch: BlockId,
    pub way: Register,
    pub carried: Register,
    pub outer_handler: Option<BlockId>,
    pub outer_abandon: Option<BlockId>,
    pub line: Line,
    pub relays: Vec<BlockId>,
}

pub struct Pending {
    block: BlockId,
    label: Name,
    controls: Vec<Control>,
    line: Line,
}

pub const THROWN: i64 = 0;

impl Builder<'_, '_> {
    pub fn leave(&mut self, depth: usize, line: Line, last: &mut dyn FnMut(&mut Self)) {
        let found = self.controls.iter().enumerate().skip(depth).rev().find_map(|(position, control)| match control {
            Control::Finally(index) => Some((position, *index)),
            Control::Loop { .. } | Control::Switch { .. } | Control::Cleanup => None,
        });
        let handler = self.handler;
        let controls = self.controls.clone();
        for control in controls[found.map_or(depth, |(position, _)| position)..].iter().rev() {
            if let Control::Loop { iterator: Some(iterator), handler, .. } = control {
                self.leave_handler(*handler, line);
                self.free(*iterator, line);
            }
        }
        let Some((position, index)) = found else {
            last(self);
            self.handler = handler;

            return;
        };
        let relay = self.block();
        self.enter_final(index, relay, line);
        let after = self.current;
        let (controls, abandon) = (self.controls.split_off(position), self.abandon);
        self.handler = self.finals[index].outer_handler;
        self.abandon = self.finals[index].outer_abandon;
        self.start(relay);
        self.leave(depth, line, last);
        self.controls.extend(controls);
        self.handler = handler;
        self.abandon = abandon;
        self.start(after);
    }

    fn leave_handler(&mut self, handler: Option<BlockId>, line: Line) {
        if handler != self.handler {
            self.handler = handler;
            let next = self.block();
            self.jump_into(next, line);
        }
    }

    pub fn free(&mut self, register: Register, line: Line) {
        self.emit(Instruction::Unset(Place::value(Operand::Register(register))), line);
    }

    pub fn enter_final(&mut self, index: usize, relay: BlockId, line: Line) {
        self.finals[index].relays.push(relay);
        let (way, entry) = (self.finals[index].way, self.finals[index].entry);
        let number = Operand::int(self.finals[index].relays.len() as i64);
        self.copy_into(way, number, line);
        self.jump(entry, line);
    }

    pub fn has_final(&self) -> bool {
        self.controls.iter().any(|control| matches!(control, Control::Finally(_)))
    }

    pub fn leave_loop(&mut self, levels: usize, is_break: bool, line: Line) {
        let targets = self.controls.iter().enumerate().rev().filter_map(|(position, control)| match control {
            Control::Loop { exit, next, .. } => Some((position, if is_break { *exit } else { *next }, false)),
            Control::Switch { exit } => Some((position, *exit, true)),
            Control::Finally(_) | Control::Cleanup => None,
        });
        let targets: Vec<_> = targets.collect();
        let word = if is_break { "break" } else { "continue" };
        if targets.is_empty() {
            return self.unit.fatal(line, format!("'{word}' not in the 'loop' or 'switch' context"));
        }
        let Some((position, target, is_switch)) = levels.checked_sub(1).and_then(|level| targets.get(level)).copied() else {
            return self.unit.fatal(line, format!("Cannot '{word}' {levels} level{}", if levels == 1 { "" } else { "s" }));
        };
        self.check_way_out(position, line);
        if is_switch && !is_break {
            let outer = if targets.len() > levels { format!(". Did you mean to use \"continue {}\"?", levels + 1) } else { String::new() };
            let level = if levels == 1 { String::new() } else { format!(" {levels}") };
            self.unit.notice(line, "Warning", format!("\"continue{level}\" targeting switch is equivalent to \"break{level}\"{outer}"));
        }
        self.leave(position + 1, line, &mut |builder| builder.jump(target, line));
    }

    fn check_way_out(&self, depth: usize, line: Line) {
        if self.controls[depth..].contains(&Control::Cleanup) {
            self.unit.fatal(line, "jump out of a finally block is disallowed");
        }
    }

    pub fn label(&mut self, label: Name, line: Line) {
        let block = self.block();
        self.jump_into(block, line);
        if self.labels.insert(label.clone(), (block, self.controls.clone())).is_some() {
            self.unit.fatal(line, format!("Label '{label}' already defined"));
        }
    }

    pub fn goto(&mut self, label: Name, line: Line) {
        self.pending.push(Pending { block: self.current, label, controls: self.controls.clone(), line });
        let next = self.block();
        self.start(next);
    }

    pub fn finish_jumps(&mut self) {
        for Pending { block, label, controls, line } in std::mem::take(&mut self.pending) {
            let Some((target, outer)) = self.labels.get(&label).cloned() else {
                self.unit.fatal(line, format!("'goto' to undefined label '{label}'"));
                continue;
            };
            let depth = controls.iter().zip(&outer).take_while(|(left, right)| left == right).count();
            if outer[depth..].contains(&Control::Cleanup) {
                self.unit.fatal(line, "jump into a finally block is disallowed");
                continue;
            }
            if outer[depth..].iter().any(|control| matches!(control, Control::Loop { .. } | Control::Switch { .. })) {
                self.unit.fatal(line, "'goto' into loop or switch statement is disallowed");
                continue;
            }
            self.controls = controls;
            self.check_way_out(depth, line);
            self.handler = self.blocks[block].handler;
            self.abandon = self.blocks[block].abandon;
            self.current = block;
            self.leave(depth, line, &mut |builder| builder.jump(target, line));
        }
    }

    pub fn finish_finals(&mut self) {
        for index in 0..self.finals.len() {
            let (way, carried, line) = (self.finals[index].way, self.finals[index].carried, self.finals[index].line);
            self.handler = self.finals[index].outer_handler;
            self.abandon = self.finals[index].outer_abandon;
            self.start(self.finals[index].dispatch);
            for (number, relay) in (1..).zip(self.finals[index].relays.clone()) {
                let test = self.compute(Operator::Identical, vec![Operand::Register(way), Operand::int(number)], line);
                let next = self.block();
                self.branch(test, relay, next, line);
                self.start(next);
            }
            self.end(End::Throw(Operand::Register(carried)), line);
        }
    }
}
