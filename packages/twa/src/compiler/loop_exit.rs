use super::loops::suspends_each_round;
use super::{Compiler, MOST_ROUNDS};
use crate::ast::{At, Expr, Kind as StatementKind, Node, Statement};
use crate::error::Result;
use crate::routine::Frame;
use std::rc::Rc;

pub(super) struct Exit {
    condition: *const Expr,
    before: Option<String>,
    start: At,
    is_suspended: bool,
}

impl Compiler<'_> {
    pub(super) fn follow_exits(&mut self, conditions: &[Expr], body: &[Statement], before: Option<&String>, at: &At) {
        if !matches!(conditions, [] | [Expr { node: Node::Bool(true), .. }]) {
            return;
        }
        for statement in body {
            if let StatementKind::Block(inner) = &statement.kind {
                self.follow_exits(&[], inner, before, at);
            }
            if let StatementKind::If { clauses, otherwise } = &statement.kind
                && let ([(condition, then)], []) = (&clauses[..], &otherwise[..])
                && leaves(then)
            {
                self.exits.push(Exit {
                    condition: std::ptr::from_ref(condition),
                    before: before.cloned(),
                    start: at.clone(),
                    is_suspended: suspends_each_round(body),
                });
            }
        }
    }

    pub(super) fn leaves_loop(&mut self, condition: &Expr, then: &str, next: &str, frame: &Rc<Frame>, at: &At) -> Result<bool> {
        let Some(exit) = self.exits.iter().rposition(|exit| std::ptr::eq(exit.condition, condition)) else { return Ok(false) };
        let Exit { before, start, is_suspended, .. } = self.exits.swap_remove(exit);
        let (leaves, rounds) = self.loop_condition(std::slice::from_ref(condition), is_suspended, frame, &start)?;
        let Some(rounds) = rounds else {
            return self.branch(&leaves, then, next, then, at).map(|()| true);
        };
        let counted = self.next(frame, at);
        self.branch(&leaves, then, &counted, &counted, at)?;
        self.count_rounds(before.as_deref(), &rounds, MOST_ROUNDS, frame, &start)?;

        self.jump(next, then, at).map(|()| true)
    }
}

fn leaves(body: &[Statement]) -> bool {
    body.last().is_some_and(|statement| match &statement.kind {
        StatementKind::Break(_) | StatementKind::Return(_) => true,
        StatementKind::Block(body) => leaves(body),
        StatementKind::Expression(expression) => matches!(expression.node, Node::Throw(_)),
        _ => false,
    })
}
