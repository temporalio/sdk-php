use super::Builder;
use super::assignment::has_reference;
use super::form::{Form, form};
use super::jump::Control;
use crate::late::{Instruction, Iteration, Late, Passed};
use mago_syntax::cst::{DoWhile, Expression, For, ForBody, Foreach, ForeachBody, ForeachTarget, Statement, While, WhileBody};
use twa_ir::graph::{BlockId, Line, Operand, Slot};

impl Builder<'_, '_> {
    fn body(&mut self, exit: BlockId, next: BlockId, statements: &[Statement]) {
        self.guarded_body(Control::Loop { exit, next, iterator: None, handler: self.handler }, statements);
    }

    fn guarded_body(&mut self, control: Control, statements: &[Statement]) {
        self.controls.push(control);
        self.statements(statements);
        self.controls.pop();
    }

    pub fn while_loop(&mut self, statement: &While) {
        let line = self.unit.line(statement);
        let (head, body, exit) = (self.block(), self.block(), self.block());
        self.jump_into(head, line);
        self.test(statement.condition, body, exit);
        self.start(body);
        self.body(
            exit,
            head,
            match &statement.body {
                WhileBody::Statement(statement) => std::slice::from_ref(statement),
                WhileBody::ColonDelimited(body) => body.statements.as_slice(),
            },
        );
        self.jump(head, line);
        self.start(exit);
    }

    pub fn do_while(&mut self, statement: &DoWhile) {
        let line = self.unit.line(statement);
        let (body, test, exit) = (self.block(), self.block(), self.block());
        self.jump_into(body, line);
        self.body(exit, test, std::slice::from_ref(statement.statement));
        self.jump_into(test, self.unit.line(statement.condition));
        self.test(statement.condition, body, exit);
        self.start(exit);
    }

    pub fn for_loop(&mut self, statement: &For) {
        let line = self.unit.line(statement);
        let (head, body, step, exit) = (self.block(), self.block(), self.block(), self.block());
        for value in statement.initializations.iter() {
            self.expression(value);
        }
        self.jump_into(head, line);
        let mut condition = Operand::bool(true);
        for value in statement.conditions.iter() {
            condition = self.expression(value);
        }
        let condition = self.truth(condition, line);
        self.branch(condition, body, exit, line);
        self.start(body);
        self.body(
            exit,
            step,
            match &statement.body {
                ForBody::Statement(statement) => std::slice::from_ref(statement),
                ForBody::ColonDelimited(body) => body.statements.as_slice(),
            },
        );
        self.jump_into(step, line);
        for value in statement.increments.iter() {
            self.expression(value);
        }
        self.jump(head, line);
        self.start(exit);
    }

    pub fn foreach(&mut self, statement: &Foreach) {
        let line = self.unit.line(statement);
        let (key, value) = match &statement.target {
            ForeachTarget::Value(target) => (None, target.value),
            ForeachTarget::KeyValue(target) => (Some(target.key), target.value),
        };
        if let Some(key) = key {
            self.check_key(key);
        }
        let reference = match form(value) {
            Form::Reference(target) => Some(target),
            _ => None,
        };
        let by_reference = reference.is_some() || has_reference(value);
        let source = if by_reference && self.is_place(statement.expression) {
            Passed::Place(self.place(statement.expression))
        } else {
            Passed::Value(self.expression(statement.expression))
        };
        let hidden = self.slots.iter().filter(|name| name.starts_with('#')).count();
        let position = self.slot(format!("#{}", hidden + 1).into());
        let start = if by_reference { Iteration::StartShared } else { Iteration::Start };
        let register = self.register();
        self.emit_into(register, Late::Iterate(start, source, position), line);
        let iterator = Operand::Register(register);
        let (head, body, exit) = (self.block(), self.block(), self.block());
        self.jump_into(head, line);
        let passed = || Passed::Value(iterator.clone());
        let test = self.emit(Late::Iterate(Iteration::Next, passed(), position), line);
        self.branch(test, body, exit, line);
        self.start(body);
        self.item(reference, value, by_reference, passed(), position, line);
        if let Some(key) = key {
            let found = self.emit(Late::Iterate(Iteration::Key, passed(), position), line);
            self.assign_to(key, found, line);
        }
        self.guarded_body(
            Control::Loop { exit, next: head, iterator: Some(register), handler: self.handler },
            match &statement.body {
                ForeachBody::Statement(statement) => std::slice::from_ref(statement),
                ForeachBody::ColonDelimited(body) => body.statements.as_slice(),
            },
        );
        self.jump(head, line);
        self.start(exit);
        self.free(register, line);
    }

    fn check_key(&self, key: &Expression) {
        match form(key) {
            Form::Reference(_) => self.unit.fatal(self.unit.line(key), "Key element cannot be a reference"),
            Form::List(_) => self.unit.fatal(self.unit.line(key), "Cannot use list as key element"),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn item(&mut self, reference: Option<&Expression>, value: &Expression, by_reference: bool, passed: Passed, position: Slot, line: Line) {
        let iteration = if by_reference { Iteration::SharedItem } else { Iteration::Item };
        let found = self.emit(Late::Iterate(iteration, passed, position), line);
        match reference {
            Some(target) => {
                let place = self.target(target);
                self.emit(Instruction::Bind(place, found), line);
            }
            None => self.assign_to(value, found, line),
        }
    }
}
