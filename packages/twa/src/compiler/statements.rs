use super::comparison::{comparison, equal, is_loosely_equal};
use super::flow::{endless, spins};
use super::guesses::Question;
use super::{Compiler, unsupported};
use crate::ast::Function;
use crate::ast::{At, Case, Expr, Kind as StatementKind, Node, Operator, Statement};
use crate::error::Error;
use crate::error::INSTALL;
use crate::error::Result;
use crate::routine::{Frame, Place};
use crate::types::{Kind, is_replaying};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn statements(&mut self, statements: &[Statement], frame: &Rc<Frame>) -> Result<()> {
        for statement in statements {
            self.statement(statement, frame)?;
            if self.types.ends(statement, &frame.environment)? {
                break;
            }
        }

        Ok(())
    }

    pub(super) fn statement(&mut self, statement: &Statement, frame: &Rc<Frame>) -> Result<()> {
        let at = &statement.at;
        match &statement.kind {
            StatementKind::Expression(value) => {
                let is_unknown = |expression: &Expr| self.types.is_unknown(&self.expression_type(expression, &frame.environment)?);
                if matches!(value.node, Node::StaticMethod { .. }) && is_unknown(value)? {
                    return Err(self.unknown_call(at, value, frame)?);
                }
                self.expression(value, frame).map(drop)
            }
            StatementKind::Return(value) => self.leave(value.as_ref(), true, frame, at),
            StatementKind::If { clauses, otherwise } => self.condition(clauses, otherwise, frame, at),
            StatementKind::For { init, conditions, advance, body } if init.is_empty() && advance.is_empty() && spins(conditions, body) => endless(at),
            StatementKind::DoWhile { body, condition } if spins(std::slice::from_ref(condition), body) => endless(at),
            StatementKind::For { init, conditions, advance, body } => self.repeat(init, conditions, advance, body, frame, at),
            StatementKind::Foreach { array, key, value, body } => self.iterate(array, key.as_ref(), value, body, frame, at),
            StatementKind::DoWhile { body, condition } => self.repeat_after(body, condition, frame, at),
            StatementKind::Break(levels) => self.leave_loop(*levels, true, frame, at),
            StatementKind::Continue(levels) => self.leave_loop(*levels, false, frame, at),
            StatementKind::Try { body, catches, finally } => self.guard(body, catches, finally.as_ref(), frame, at),
            StatementKind::Switch { subject, cases } => self.switch(subject, cases, frame, at),
            StatementKind::Unset(values) => values.iter().try_for_each(|value| self.unset(value, frame)),
            StatementKind::Block(body) => self.statements(body, frame),
            StatementKind::Nothing | StatementKind::Label(_) => Ok(()),
            StatementKind::Goto(_) => unsupported(at, "goto to a label that is not in a statement list around it"),
            StatementKind::Unsupported(reason) => unsupported(at, reason),
        }
    }

    pub(super) fn subject(&mut self, subject: &Expr, frame: &Rc<Frame>, at: &At) -> Result<Place> {
        if let Node::Variable(name) = &subject.node
            && let Some(place) = self.place(name, frame)
        {
            return Ok(place);
        }
        let place = self.slot(frame, "subject");
        let value = self.expression(subject, frame)?;
        self.store(&place, &value, at)?;

        Ok(place)
    }

    fn switch(&mut self, subject: &Expr, cases: &[Case], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let kind = self.expression_type(subject, &frame.environment)?;
        let place = self.subject(subject, frame, at)?;

        let end = self.next(frame, at);
        let bodies: Vec<_> = cases.iter().map(|case| self.next(frame, &case.at)).collect();
        let mut default = &end;
        for (case, body) in cases.iter().zip(&bodies) {
            let Some(condition) = &case.condition else {
                default = body;
                continue;
            };
            let value = self.expression(condition, frame)?;
            let other = self.expression_type(condition, &frame.environment)?;
            let test = if kind.is_opaque() || other.is_opaque() {
                let text = format!("{} == {}", self.operand_text(subject), self.operand_text(condition));
                let normal = self.known_operand(condition, frame).and_then(|value| comparison(Operator::Equal, &self.load(&place), &value));
                self.guess(&Question { text, parts: vec![subject, condition], normal, lasts: true }, frame, &case.at)?
            } else {
                if !is_loosely_equal(subject, &kind, condition, &other) {
                    return unsupported(&case.at, "loose comparison");
                }
                equal(&self.load(&place), &kind, &value, &other, &case.at)?
            };
            let next = self.next(frame, &case.at);
            self.branch(&test, body, &next, &next, &case.at)?;
        }
        self.jump(default, &end, at)?;

        for (index, case) in cases.iter().enumerate() {
            self.block = Some(bodies[index].clone());
            self.looped(&case.body, &end, &end, frame)?;
            self.jump(bodies.get(index + 1).unwrap_or(&end), &end, &case.at)?;
        }

        Ok(())
    }

    pub(super) fn condition(&mut self, clauses: &[(Expr, Vec<Statement>)], otherwise: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let end = self.next(frame, at);
        if let Some(first) = clauses.iter().position(|(condition, _)| condition.any(&mut is_replaying)) {
            let mut guarded = clauses[first..].iter().flat_map(|(_, body)| body).chain(otherwise);
            if guarded.all(|statement| self.only_logs(statement, frame)) {
                for (condition, _) in clauses {
                    condition.walk(&mut |part| {
                        self.log_guards.insert(std::ptr::from_ref(part));
                    });
                }
            }
        }
        for (condition, body) in clauses {
            match self.types.absent_test(condition, &frame.environment)? {
                Some(false) => continue,
                Some(true) => {
                    self.statements(body, frame)?;
                    return self.jump(&end, &end, at);
                }
                None => {}
            }
            let at = &condition.at;
            let (then, next) = (self.next(frame, at), self.next(frame, at));
            if !self.leaves_loop(condition, &then, &next, frame, at)? {
                let condition = self.truth(condition, frame)?;
                self.branch(&condition, &then, &next, &then, at)?;
            }
            self.statements(body, frame)?;
            self.jump(&end, &next, at)?;
        }
        self.statements(otherwise, frame)?;

        self.jump(&end, &end, at)
    }

    fn only_logs(&self, statement: &Statement, frame: &Rc<Frame>) -> bool {
        match &statement.kind {
            StatementKind::Block(body) => body.iter().all(|statement| self.only_logs(statement, frame)),
            StatementKind::Expression(Expr { node: Node::Method { owner, arguments, .. }, .. }) => {
                self.types.of(owner, &frame.environment).is_ok_and(|kind| kind.kind == Kind::Logger)
                    && !arguments.iter().any(|argument| argument.value.any(&mut is_effect))
            }
            _ => false,
        }
    }
}

fn is_effect(node: &Node) -> bool {
    match node {
        Node::Function { name, fallback, .. } => crate::lint::outside_effect(fallback.as_deref().unwrap_or(name)).is_some(),
        Node::Compound(..) | Node::Increment { .. } => true,
        _ => is_call(node),
    }
}

pub(super) fn demand_body(class: &str, method: &Function, at: &At) -> Result<()> {
    if method.is_abstract {
        return Err(Error::refused(at, format!("The body of the method {}() of the class {class} has no source in the project", method.name), &INSTALL));
    }

    Ok(())
}

fn is_call(node: &Node) -> bool {
    matches!(
        node,
        Node::New { .. }
            | Node::Method { .. }
            | Node::MethodReference { .. }
            | Node::StaticMethod { .. }
            | Node::Function { .. }
            | Node::Invoke { .. }
            | Node::Yield(_)
            | Node::YieldFrom(_)
            | Node::Assign(..)
            | Node::Throw(_)
    )
}
