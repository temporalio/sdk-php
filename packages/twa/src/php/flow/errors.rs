use super::Reader;
use super::functions::without_a_dollar;
use crate::flow::{Action, Catch, Name, Throw as Thrown, Try as Attempt};
use crate::php::types::atoms;
use mago_codex::ttype::atomic::TAtomic;
use mago_span::HasSpan;
use mago_syntax::cst::{Expression, Hint, Throw, Try, TryCatchClause, Variable};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn attempt(&mut self, attempt: &'arena Try<'arena>) {
        let body = self.block(&attempt.block.statements);
        let catches = attempt.catch_clauses.iter();
        let catches = catches.map(|clause| self.catch(clause)).collect();
        let last = attempt.finally_clause.as_ref();
        let last = last.map_or(vec![], |clause| self.block(&clause.block.statements));
        let attempt_step = Attempt {
            body,
            catches,
            last,
        };
        self.step(attempt, Action::Try(attempt_step));
    }

    fn catch(&mut self, clause: &'arena TryCatchClause<'arena>) -> Catch {
        let variable = clause.variable.as_ref();
        let name = variable.map(|variable| without_a_dollar(variable.name));
        self.caught.push(name.clone());
        let body = self.block(&clause.block.statements);
        self.caught.pop();
        let mut classes = vec![];
        self.classes_of_hint(&clause.hint, &mut classes);
        Catch {
            line: self.body.line(clause.span()),
            classes,
            name: name.map(Name::Local),
            body,
        }
    }

    fn classes_of_hint(&self, hint: &Hint, classes: &mut Vec<String>) {
        match hint {
            Hint::Union(union) => {
                self.classes_of_hint(union.left, classes);
                self.classes_of_hint(union.right, classes);
            }
            Hint::Parenthesized(hint) => self.classes_of_hint(hint.hint, classes),
            Hint::Identifier(name) => {
                classes.push(self.body.original_name(self.body.names.get(name)))
            }
            hint => classes.push(self.body.text(hint)),
        }
    }

    pub(super) fn throw(&mut self, throw: &'arena Throw<'arena>) {
        self.value(throw.exception);
        let thrown = self.thrown(throw.exception);
        self.step(throw, Action::Throw(thrown));
    }

    fn thrown(&self, exception: &'arena Expression<'arena>) -> Thrown {
        if let Expression::Variable(Variable::Direct(variable)) = exception.unparenthesized() {
            let name = Some(without_a_dollar(variable.name));
            if let Some(depth) = self.caught.iter().rev().position(|caught| *caught == name) {
                return Thrown::Caught(depth as u32);
            }
        }
        let kinds = self.body.kind(exception).map(atoms).unwrap_or_default();
        let kinds = kinds.into_iter().filter(|atomic| !atomic.is_null());
        let classes = kinds.map(|atomic| match atomic {
            TAtomic::Object(object) => object.get_name(),
            _ => None,
        });
        let classes = classes.map(|class| Some(self.body.original_name(class?.as_bytes())));
        match classes.collect::<Option<Vec<_>>>() {
            Some(classes) if !classes.is_empty() => Thrown::New(classes),
            _ => Thrown::NotKnown,
        }
    }

    pub(super) fn forget_the_error(&mut self, name: &Name) {
        if let Name::Local(name) = name {
            let caught = self.caught.iter_mut();
            for caught in caught.filter(|caught| caught.as_ref() == Some(name)) {
                *caught = None;
            }
        }
    }
}
