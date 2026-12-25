use super::shape::Type;
use crate::ast::{Expr, Function, Kind as StatementKind, Node, Statement};
use crate::compiler::is_write;

const MUTEX: &str = "Temporal\\Workflow\\Mutex";

pub fn single_return(method: &Function) -> Option<&Expr> {
    let returns: Vec<&Expr> = statements(&method.body)
        .into_iter()
        .filter_map(|statement| match &statement.kind {
            StatementKind::Return(value) => value.as_ref(),
            _ => None,
        })
        .collect();
    match returns[..] {
        [value] => Some(value),
        _ => None,
    }
}

pub(super) fn single_assignment<'e>(function: &'e Function, name: &str) -> Option<&'e Expr> {
    match assignments(function, name)?[..] {
        [value] if function.parameters.iter().all(|parameter| parameter.name != name) => {
            (!value.any(&mut |node| matches!(node, Node::Variable(other) if other == name))).then_some(value)
        }
        _ => None,
    }
}

pub fn is_unchanged(function: &Function, name: &str) -> bool {
    assignments(function, name).is_some_and(|values| values.is_empty())
}

fn assignments<'e>(function: &'e Function, name: &str) -> Option<Vec<&'e Expr>> {
    let is_variable = |expression: &Expr| matches!(&expression.node, Node::Variable(other) if other == name);
    let mentions = |expression: &Expr| expression.any(&mut |node| matches!(node, Node::Variable(other) if other == name));
    let mut values = vec![];
    let mut is_changed = false;
    for statement in statements(&function.body) {
        match &statement.kind {
            StatementKind::Foreach { key, value, .. } => is_changed |= mentions(value) || key.as_ref().is_some_and(mentions),
            StatementKind::Try { catches, .. } => is_changed |= catches.iter().any(|catch| catch.variable.as_deref() == Some(name)),
            StatementKind::Unset(values) => is_changed |= values.iter().any(mentions),
            _ => {}
        }
        for expression in expressions(statement) {
            match &expression.node {
                Node::Assign(left, right) if is_variable(left) => values.push(&**right),
                Node::Assign(left, _) | Node::Compound(_, left, _) | Node::Increment { target: left, .. } => is_changed |= mentions(left),
                Node::Closure(closure) => is_changed |= closure.uses.iter().any(|item| item.name == name && item.by_reference),
                Node::Function { .. } if is_write(&expression.node) => is_changed |= mentions(expression),
                _ => {}
            }
        }
    }

    (!is_changed).then_some(values)
}

pub fn constant<'e>(expression: &'e Expr, function: &'e Function) -> &'e Expr {
    match &expression.node {
        Node::Variable(name) => single_assignment(function, name).map_or(expression, |value| constant(value, function)),
        _ => expression,
    }
}

pub(super) fn mentions(body: &[Statement], method: &str) -> bool {
    body.iter().any(|statement| {
        statement.any(&mut |node| match node {
            Node::Method { name, .. } | Node::StaticMethod { name, .. } | Node::MethodReference { name, .. } | Node::String(name) => {
                name.eq_ignore_ascii_case(method)
            }
            Node::Closure(inner) => mentions(&inner.body, method),
            _ => false,
        })
    })
}

pub fn statements(body: &[Statement]) -> Vec<&Statement> {
    let mut result = vec![];
    for statement in body {
        statement.walk(&mut |statement| result.push(statement));
    }

    result
}

pub fn expressions(statement: &Statement) -> Vec<&Expr> {
    let mut result = vec![];
    for expression in statement.expressions() {
        expression.walk(&mut |expression| result.push(expression));
    }

    result
}

pub fn is_mutex(value: &Type) -> bool {
    value.class.as_deref() == Some(MUTEX)
}
