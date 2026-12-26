use super::Reader;
use crate::flow::{Action, Call, Step, Test, Value};
use mago_span::HasSpan;
use mago_syntax::cst::Expression;

pub struct Open {
    line: u32,
    test: Test,
    outer: Vec<Step>,
}

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn value(&mut self, expression: &'arena Expression<'arena>) -> Value {
        let value = self.raw(expression);
        self.calls_at(expression);
        value
    }

    pub(super) fn raw(&mut self, expression: &'arena Expression<'arena>) -> Value {
        let outer = self.open.len();
        let value = self.link(expression);
        while self.open.len() > outer {
            self.close();
        }
        value
    }

    pub(super) fn object(&mut self, expression: &'arena Expression<'arena>) -> Value {
        let value = self.link(expression);
        self.calls_at(expression);
        value
    }

    pub(super) fn go_on_with(&mut self, object: &'arena Expression<'arena>) {
        let open = Open {
            line: self.body.line(object.span()),
            test: self.is_null(object, false),
            outer: std::mem::take(&mut self.steps),
        };
        self.open.push(open);
    }

    fn close(&mut self) {
        if let Some(Open { line, test, outer }) = self.open.pop() {
            let then = std::mem::replace(&mut self.steps, outer);
            self.choice_at(line, test, then, vec![]);
        }
    }

    pub(super) fn calls_at(&mut self, at: &impl HasSpan) {
        let calls = self.sites.take(at.span());
        self.calls(calls);
    }

    pub(super) fn calls(&mut self, sites: Vec<u32>) {
        for site in sites {
            let line = self.sites.site(site).line;
            let action = Action::Call(Call {
                site,
                object: None,
                arguments: vec![],
            });
            self.steps.push(Step { line, action });
        }
    }
}
