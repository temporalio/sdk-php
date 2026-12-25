use super::execute::Flow;
use super::frame::{Activation, Frame, Held};
use super::{Engine, Outcome};
use crate::value::Value;
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_php::rows::Inclusion;
use twa_php::source::{self, Problem};

impl Engine<'_> {
    pub fn evaluate(&mut self, frame: &Frame, inclusion: Inclusion, value: &Value) -> Outcome<Held> {
        if inclusion != Inclusion::Eval {
            return Err(self.unknown("Construct", format!("{} of a file", inclusion.name())));
        }
        let code = self.text_of(value)?;
        let (path, line) = self.place();
        let path = format!("{path}({line}) : eval()'d code").into();
        let source = [b"<?php ", &code[..]].concat();
        let compiled = match source::compile(&source, &path, self.compiled.len() as u32) {
            Ok(compiled) => compiled,
            Err(Problem::Parse(line, message)) => return Err(self.parse_error(&message, &path, line)),
            Err(Problem::Fatal(line, message)) => return Err(self.fatal_at(message, &path, line)),
            Err(Problem::Unknown(_, reason)) => return Err(self.unknown("EvalConstruct", reason)),
        };
        for notice in &compiled.notices {
            self.report_at(notice.number(), &notice.message, &path, notice.line)?;
        }
        let is_strict = compiled.functions[0].signature.is_strict;
        self.compiled.extend(compiled.functions.into_iter().map(Rc::new));
        let outer = &frame.activation;
        let activation = Rc::new(Activation {
            name: None,
            function: outer.function.clone(),
            path: Some(path),
            line: Flag::new(1),
            variables: outer.variables.clone(),
            this: outer.this.clone(),
            scope: outer.scope.clone(),
            late: outer.late.clone(),
            arguments: RefCell::default(),
            named: vec![],
            closure: None,
            is_strict,
            is_hidden: false,
        });
        self.stack.push(activation.clone());
        let result = self.frame(compiled.main, activation).and_then(|mut inner| self.execute(&mut inner));
        self.stack.pop();
        match result? {
            Flow::Return(held) => Ok(Held::Value(held.into_value())),
            Flow::Suspend { .. } => Err(self.unknown("Yield", "a yield outside a function")),
        }
    }
}
