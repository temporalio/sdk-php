use crate::ast::{Expr, Kind as Statement, Node, Statement as Line};
use crate::error::Result;
use crate::project::Project;
use crate::rules::{self};
use crate::value::parse_value;
use serde_json::Value;

pub(crate) fn looped(message: String, operations: Option<&str>) -> String {
    match (message.strip_suffix(rules::BOUND_ADVICE), operations) {
        (Some(start), Some(operations)) => format!(
            "{start} The run repeats {operations} and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable."
        ),
        _ => message,
    }
}

pub(crate) fn endless(project: &Project, class: &str) -> Result<bool> {
    let workflow = project.workflow(class)?;
    let handlers = std::iter::once(&workflow.handler).chain(workflow.signals.iter().chain(&workflow.updates).map(|(_, handler)| handler));
    for handler in handlers {
        if project.method(class, handler)?.is_some_and(|method| has_endless_loop(&method.body)) {
            return Ok(true);
        }
    }

    Ok(project.registrations(class)?.iter().filter_map(|registration| registration.handler.as_ref()).any(|handler| has_endless_loop(&handler.body)))
}

fn has_endless_loop(statements: &[Line]) -> bool {
    let always = |condition: Option<&Expr>| condition.is_none_or(|condition| matches!(condition.node, Node::Bool(true)));
    statements.iter().any(|statement| match &statement.kind {
        Statement::For { conditions, body, .. } if always(conditions.last()) => !exits(body),
        Statement::DoWhile { body, condition } if always(Some(condition)) => !exits(body),
        Statement::If { clauses, otherwise } => clauses.iter().any(|(_, body)| has_endless_loop(body)) || has_endless_loop(otherwise),
        Statement::For { body, .. } | Statement::DoWhile { body, .. } | Statement::Foreach { body, .. } | Statement::Block(body) => has_endless_loop(body),
        Statement::Try { body, catches, .. } => has_endless_loop(body) || catches.iter().any(|caught| has_endless_loop(&caught.body)),
        _ => false,
    })
}

fn exits(statements: &[Line]) -> bool {
    statements.iter().any(|statement| match &statement.kind {
        Statement::Break(_) | Statement::Return(_) => true,
        Statement::Expression(expression) => matches!(expression.node, Node::Throw(_)),
        Statement::If { clauses, otherwise } => clauses.iter().any(|(_, body)| exits(body)) || exits(otherwise),
        Statement::For { body, .. } | Statement::DoWhile { body, .. } | Statement::Foreach { body, .. } | Statement::Block(body) => exits(body),
        Statement::Try { body, catches, finally } => {
            exits(body) || catches.iter().any(|caught| exits(&caught.body)) || finally.as_ref().is_some_and(|finally| exits(finally))
        }
        Statement::Switch { cases, .. } => cases.iter().any(|case| exits(&case.body)),
        _ => false,
    })
}

pub(crate) fn cut_loops(report: &Value, variable: &str) -> Vec<String> {
    let last = report["trace"].as_array().and_then(|trace| trace.last()).and_then(|entry| entry["state"][variable].as_str());

    last.map_or_else(Vec::new, |state| cut_of(&parse_value(state)))
}

pub(crate) fn cut_of(state: &Value) -> Vec<String> {
    state["cut"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}
