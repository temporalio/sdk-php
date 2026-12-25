use crate::ast::{At, Expr, Kind as StatementKind, Node, Statement};
use crate::error::{Action, Error, Result};

pub(crate) fn falls_through(statements: &[Statement]) -> bool {
    statements.last().is_none_or(|statement| match &statement.kind {
        StatementKind::Return(_) => false,
        StatementKind::Expression(expression) => !matches!(expression.node, Node::Throw(_)),
        StatementKind::If { clauses, otherwise } => clauses.iter().any(|(_, body)| falls_through(body)) || falls_through(otherwise),
        StatementKind::For { conditions, body, .. } => !matches!(conditions.as_slice(), [] | [Expr { node: Node::Bool(true), .. }]) || breaks(body),
        StatementKind::Block(body) => falls_through(body),
        _ => true,
    })
}

pub(super) fn breaks(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match &statement.kind {
        StatementKind::Break(_) => true,
        StatementKind::If { clauses, otherwise } => clauses.iter().any(|(_, body)| breaks(body)) || breaks(otherwise),
        StatementKind::For { body, .. } | StatementKind::Foreach { body, .. } | StatementKind::DoWhile { body, .. } | StatementKind::Block(body) => {
            breaks(body)
        }
        StatementKind::Try { body, catches, .. } => breaks(body) || catches.iter().any(|catch| breaks(&catch.body)),
        StatementKind::Switch { .. } => true,
        _ => false,
    })
}

pub(super) fn spins(conditions: &[Expr], body: &[Statement]) -> bool {
    matches!(conditions, [] | [Expr { node: Node::Bool(true), .. }])
        && body.iter().all(|statement| match &statement.kind {
            StatementKind::Block(inner) => spins(&[], inner),
            StatementKind::Continue(levels) => *levels == 1,
            _ => false,
        })
}

pub(super) fn endless<T>(at: &At) -> Result<T> {
    let action = Action::Do("The workflow task does not end, because the condition is always true and the body does nothing");
    Err(Error::refused(at, "Unsupported loop that never ends", &action))
}
