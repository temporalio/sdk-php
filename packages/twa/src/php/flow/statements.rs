use super::loops::Level;
use super::names::Target;
use super::{ANY_VARIABLE, NO_SYNTAX, Reader};
use crate::flow::{Action, Case, Check, Name, Reads, Step, Value};
use mago_span::HasSpan;
use mago_syntax::cst::{
    DeclareBody, Expression, If, IfBody, Statement, Static, Switch, SwitchCase, Variable,
};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn statements(
        &mut self,
        statements: impl IntoIterator<Item = &'arena Statement<'arena>>,
    ) {
        for statement in statements {
            self.statement(statement);
        }
    }

    pub(super) fn block(
        &mut self,
        statements: impl IntoIterator<Item = &'arena Statement<'arena>>,
    ) -> Vec<Step> {
        self.branch(|reader| reader.statements(statements)).0
    }

    fn statement(&mut self, statement: &'arena Statement<'arena>) {
        match statement {
            Statement::Expression(statement) => {
                self.value(statement.expression);
            }
            Statement::Block(block) => self.statements(&block.statements),
            Statement::Namespace(namespace) => self.statements(namespace.statements()),
            Statement::If(choice) => self.choice_of_statements(choice),
            Statement::Switch(switch) => self.switch(switch),
            Statement::While(repeat) => self.while_loop(repeat),
            Statement::DoWhile(repeat) => self.do_while_loop(repeat),
            Statement::For(repeat) => self.for_loop(repeat),
            Statement::Foreach(repeat) => self.foreach_loop(repeat),
            Statement::Break(jump) => self.leave(jump),
            Statement::Continue(jump) => self.go_on(jump),
            Statement::Try(attempt) => self.attempt(attempt),
            Statement::Return(end) => match end.value {
                Some(value) => self.give_back(value),
                None => {
                    let (value, reads) = (Value::Plain, Reads::default());
                    self.step(end, Action::Return { value, reads });
                }
            },
            Statement::Goto(jump) => self.step(jump, Action::Jump(text(jump.label.value))),
            Statement::Label(label) => self.step(label, Action::Label(text(label.name.value))),
            Statement::Echo(echo) => self.show(echo, echo.values.iter().copied()),
            Statement::EchoTag(echo) => self.show(echo, echo.values.iter().copied()),
            Statement::Unset(unset) => {
                for value in unset.values.iter() {
                    let target = self.target(value);
                    self.write(target, Value::Plain);
                }
            }
            Statement::Static(variables) => self.static_variables(variables),
            Statement::Global(global) => {
                for variable in global.variables.iter() {
                    self.write_unknown(variable);
                }
            }
            Statement::Constant(constant) => {
                for item in constant.items.iter() {
                    self.value(item.value);
                }
            }
            Statement::Declare(declare) => match &declare.body {
                DeclareBody::Statement(statement) => self.statement(statement),
                DeclareBody::ColonDelimited(body) => self.statements(&body.statements),
            },
            Statement::OpeningTag(_)
            | Statement::ClosingTag(_)
            | Statement::Inline(_)
            | Statement::Use(_)
            | Statement::Class(_)
            | Statement::Interface(_)
            | Statement::Trait(_)
            | Statement::Enum(_)
            | Statement::Function(_)
            | Statement::HaltCompiler(_)
            | Statement::Noop(_) => {}
            statement => self.step(statement, Action::NotKnown(NO_SYNTAX)),
        }
    }

    fn show(
        &mut self,
        statement: &impl HasSpan,
        values: impl Iterator<Item = &'arena Expression<'arena>>,
    ) {
        values.for_each(|value| {
            self.value(value);
        });
        self.calls_at(statement);
    }

    fn static_variables(&mut self, variables: &'arena Static<'arena>) {
        for item in variables.items.iter() {
            if let Some(value) = item.value() {
                self.value(value);
            }
            self.write_unknown_name(item.variable().name, item);
        }
    }

    fn write_unknown(&mut self, variable: &'arena Variable<'arena>) {
        match variable {
            Variable::Direct(direct) => self.write_unknown_name(direct.name, direct),
            _ => self.step(variable, Action::NotKnown(ANY_VARIABLE)),
        }
    }

    fn write_unknown_name(&mut self, name: &[u8], at: &impl HasSpan) {
        let name = Name::Local(super::functions::without_a_dollar(name));
        let target = Target::of(name, self.body.line(at.span()));
        self.write(target, Value::NotKnown);
    }

    fn choice_of_statements(&mut self, choice: &'arena If<'arena>) {
        let (then, others, last) = match &choice.body {
            IfBody::Statement(body) => {
                let others = body.else_if_clauses.iter();
                let others = others.map(|clause| (clause.condition, one(clause.statement)));
                let last = body
                    .else_clause
                    .as_ref()
                    .map(|clause| one(clause.statement));
                (one(body.statement), others.collect::<Vec<_>>(), last)
            }
            IfBody::ColonDelimited(body) => {
                let others = body.else_if_clauses.iter();
                let others = others.map(|clause| (clause.condition, clause.statements.as_slice()));
                let last = body.else_clause.as_ref();
                let last = last.map(|clause| clause.statements.as_slice());
                (body.statements.as_slice(), others.collect(), last)
            }
        };
        self.choices(choice.condition, then, &others, last.unwrap_or_default());
    }

    fn choices(
        &mut self,
        condition: &'arena Expression<'arena>,
        then: &'arena [Statement<'arena>],
        others: &[(&'arena Expression<'arena>, &'arena [Statement<'arena>])],
        last: &'arena [Statement<'arena>],
    ) {
        let test = self.test(condition, true);
        let then = self.block(then);
        let otherwise = match others.split_first() {
            Some(((condition, then), others)) => {
                let next = |reader: &mut Self| reader.choices(condition, then, others, last);
                self.branch(next).0
            }
            None => self.block(last),
        };
        self.choice(condition, test, then, otherwise);
    }

    fn switch(&mut self, switch: &'arena Switch<'arena>) {
        let subject = self.subject(switch.expression);
        self.levels.push(Level::Switch);
        let cases = switch.body.cases().iter().map(|case| {
            let check = match case {
                SwitchCase::Expression(case) => {
                    let test = |reader: &mut Self| reader.arm(&subject, "==", case.expression);
                    let (steps, test) = self.branch(test);
                    Some(Check { steps, test })
                }
                SwitchCase::Default(_) => None,
            };
            Case {
                line: self.body.line(case.span()),
                check,
                body: self.block(case.statements()),
            }
        });
        let cases = cases.collect();
        self.levels.pop();
        self.step(switch, Action::Switch(cases));
    }
}

fn one<'arena>(statement: &'arena Statement<'arena>) -> &'arena [Statement<'arena>] {
    std::slice::from_ref(statement)
}

fn text(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}
