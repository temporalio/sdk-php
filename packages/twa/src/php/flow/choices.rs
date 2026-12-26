use super::Reader;
use super::tests::is_and;
use crate::flow::{Action, Choice, Name, Step, Test, Value, Write};
use mago_span::HasSpan;
use mago_syntax::cst::{Binary, Conditional};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn choice(
        &mut self,
        at: &impl HasSpan,
        test: Test,
        then: Vec<Step>,
        otherwise: Vec<Step>,
    ) {
        self.choice_at(self.body.line(at.span()), test, then, otherwise);
    }

    pub(super) fn choice_at(
        &mut self,
        line: u32,
        test: Test,
        then: Vec<Step>,
        otherwise: Vec<Step>,
    ) {
        if !then.is_empty() || !otherwise.is_empty() || test.has_steps() {
            let action = Action::Choice(Choice {
                test,
                then,
                otherwise,
            });
            self.steps.push(Step { line, action });
        }
    }

    pub(super) fn choice_of_values(
        &mut self,
        at: &impl HasSpan,
        test: Test,
        (mut then, left): (Vec<Step>, Value),
        (mut otherwise, right): (Vec<Step>, Value),
    ) -> Value {
        let value = match (left, right) {
            (left, right) if left == right => left,
            (Value::Plain, value) | (value, Value::Plain) => value,
            (left, right) => {
                let name = Name::Made(self.made);
                self.made += 1;
                let line = self.body.line(at.span());
                then.push(made(line, &name, left));
                otherwise.push(made(line, &name, right));
                Value::Name(name)
            }
        };
        self.choice(at, test, then, otherwise);
        value
    }

    pub(super) fn conditional(&mut self, choice: &'arena Conditional<'arena>) -> Value {
        let otherwise = |reader: &mut Self| reader.value(choice.r#else);
        let Some(then) = choice.then else {
            let then = self.value(choice.condition);
            let test = self.ask(choice.condition, true);
            let otherwise = self.branch(otherwise);
            return self.choice_of_values(choice, test, (vec![], then), otherwise);
        };
        let test = self.test(choice.condition, true);
        let then = self.branch(|reader| reader.value(then));
        let otherwise = self.branch(otherwise);
        self.choice_of_values(choice, test, then, otherwise)
    }

    pub(super) fn coalesce(&mut self, binary: &'arena Binary<'arena>) -> Value {
        let then = self.value(binary.lhs);
        let test = self.is_null(binary.lhs, false);
        let otherwise = self.branch(|reader| reader.value(binary.rhs));
        self.choice_of_values(binary, test, (vec![], then), otherwise)
    }

    pub(super) fn logic(&mut self, binary: &'arena Binary<'arena>) -> Value {
        let test = self.test(binary.lhs, true);
        let (second, _) = self.branch(|reader| reader.value(binary.rhs));
        let (then, otherwise) = if is_and(&binary.operator) {
            (second, vec![])
        } else {
            (vec![], second)
        };
        self.choice(binary, test, then, otherwise);
        Value::Plain
    }
}

fn made(line: u32, name: &Name, value: Value) -> Step {
    let action = Action::Write(Write {
        name: name.clone(),
        value,
        adds: false,
    });
    Step { line, action }
}
