use super::shape::Type;
use crate::ast::{Expr, Function, Kind as StatementKind, Node, Shape, Statement};
use crate::compiler::{base, is_write};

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
    if function.parameters.iter().any(|parameter| parameter.name == name) {
        return None;
    }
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

    match values[..] {
        [value] if !is_changed && !mentions(value) => Some(value),
        _ => None,
    }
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

pub fn is_read_once(function: &Function, name: &str) -> bool {
    let is_variable = |expression: &Expr| matches!(&expression.node, Node::Variable(other) if other == name);
    let reads = |expression: &Expr| {
        let mut count = 0;
        expression.walk(&mut |part| match &part.node {
            Node::Variable(other) if other == name => count += 1,
            Node::Assign(target, _) if is_variable(base(target)) && (!is_variable(target) || std::ptr::eq(part, expression)) => count -= 1,
            _ => {}
        });
        count
    };
    let reads_in = |body: &[Statement]| statements(body).into_iter().flat_map(Statement::expressions).map(reads).sum::<i32>();
    let is_captured = function.shape != Shape::Method && !function.parameters.iter().any(|parameter| parameter.name == name) && {
        function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name)
    };
    let gives_new_value = |statement: &Statement| match &statement.kind {
        StatementKind::Foreach { value, body, .. } if is_variable(value) => reads_in(body) > 0,
        StatementKind::For { body, .. } | StatementKind::Foreach { body, .. } | StatementKind::DoWhile { body, .. } => {
            let body = match &body[..] {
                [Statement { kind: StatementKind::Block(body), .. }] => body,
                body => body,
            };
            let assigned = body
                .iter()
                .position(|statement| matches!(&statement.kind, StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) if is_variable(target)));
            assigned.is_some_and(|position| reads_in(&body[..position]) == 0)
        }
        _ => true,
    };
    let is_repeated = |statement: &&Statement| match &statement.kind {
        StatementKind::For { conditions, advance, .. } => conditions.iter().chain(advance).map(reads).sum::<i32>() > 0,
        StatementKind::DoWhile { condition, .. } => reads(condition) > 0,
        StatementKind::Label(_) => true,
        _ => false,
    };
    let all = statements(&function.body);
    let is_in_a_loop = |statement: &&Statement| statement.bodies().into_iter().map(reads_in).sum::<i32>() > 0 && !gives_new_value(statement);

    !is_captured && reads_in(&function.body) == 1 && !all.iter().any(is_repeated) && !all.iter().any(is_in_a_loop)
}
