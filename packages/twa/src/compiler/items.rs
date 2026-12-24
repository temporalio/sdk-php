use super::{Compiler, OPAQUE, unsupported};
use crate::ast::{At, Expr, Function, Kind as StatementKind, Shape};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, item_callback};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn each(&mut self, name: &str, array: &Expr, callback: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
        let kind = self.types.of(array, &frame.environment)?;
        if callback.shape != Shape::Arrow || callback.parameters.len() != 1 || kind.kind != Kind::Array || kind.nullable {
            return Ok(None);
        }
        let entry = self.fresh("entry");
        let environment = item_callback(callback, kind.element_or_mixed(), &frame.environment);
        let called = self.called(environment.clone(), &format!("{entry}.value"), frame, at)?;
        let guesses = self.guesses.take();
        let value = self.attempt(frame, &mut |compiler| compiler.item(name, &called));
        if value.is_none() && self.pure {
            self.guesses = Some(vec![]);
            self.has_unknown_items |= self.attempt(frame, &mut |compiler| compiler.item(name, &called)).is_some();
        }
        self.guesses = guesses;
        let Some(mut value) = value else { return Ok(None) };
        let block = self.block.clone();
        let array = self.expression(array, frame)?;
        if self.block != block {
            let called = self.called(environment, &format!("{entry}.value"), frame, at)?;
            value = self.item(name, &called)?;
        }
        if name == "array_filter" {
            return Ok(Some(format!("SelectSeq({array}, LAMBDA {entry} : {value})")));
        }
        let items = self.fresh("items");

        Ok(Some(format!(
            "(LET {items} == {array} IN [position \\in DOMAIN {items} |-> LET {entry} == {items}[position] IN [{entry} EXCEPT !.value = {value}]])"
        )))
    }

    pub(super) fn item(&mut self, name: &str, called: &Rc<Frame>) -> Result<String> {
        let function = called.environment.function.clone();
        let Some(StatementKind::Return(Some(body))) = function.body.first().map(|statement| &statement.kind) else {
            return unsupported(&function.at, format_args!("callback of {name}()"));
        };

        if name == "array_map" { self.pure_return(Some(body), called, &body.at) } else { self.truth(body, called) }
    }

    pub(super) fn take(&mut self, array: &Expr, is_first: bool, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(array, &frame.environment)?;
        let value = self.expression(array, frame)?;
        if kind.kind == Kind::Opaque {
            self.assign(array, OPAQUE.into(), &kind, frame)?;
            return Ok(OPAQUE.into());
        }
        let (taken, rest) = if is_first {
            (format!("Head({value}).value"), format!("Renumbered(Tail({value}))"))
        } else {
            (format!("{value}[Len({value})].value"), format!("Popped({value})"))
        };
        self.assign(array, format!("(IF {value} = <<>> THEN <<>> ELSE {rest})"), &kind, frame)?;

        Ok(format!("(IF {value} = <<>> THEN Null ELSE {taken})"))
    }
}

pub(super) fn unique(label: &str, is_used: impl Fn(&str) -> bool) -> String {
    let mut name = label.to_string();
    let mut number = 2;
    while is_used(&name) {
        name = format!("{label}_{number}");
        number += 1;
    }

    name
}
