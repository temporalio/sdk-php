use crate::api::limits::Attempts;
use crate::ast::{Argument, Expr, Node};
use crate::error::Result;
use crate::project::{Project, attribute};
use crate::types::StubOptions;

const METHOD_RETRY: &str = "Temporal\\Common\\MethodRetry";

pub fn with_attribute(project: &Project, class: &str, method: &str, mut options: StubOptions) -> Result<StubOptions> {
    let lineage = project.lineage(class)?;
    let declared = lineage.iter().flat_map(|class| &class.methods).filter(|other| other.name.eq_ignore_ascii_case(method));
    let Some(retry) = attribute(declared.map(|method| &method.attributes), METHOD_RETRY) else { return Ok(options) };
    let given = |position: usize, name: &str| argument(&retry.arguments, position, name).and_then(|value| project.evaluate(value, class).ok());
    if options.attempts.is_none_or(|attempts| attempts == 0) && !options.unknown_attempts {
        options.attempts = given(2, "maximumAttempts").and_then(|value| value.as_i64());
        if options.attempts.is_some_and(|attempts| attempts > 0) {
            options.limits.attempts = Attempts::of(Some(options.attempts));
        }
    }
    options.limits.final_exceptions.extend(argument(&retry.arguments, 4, "nonRetryableExceptions").into_iter().flat_map(|value| names(project, value, class)));

    Ok(options)
}

fn argument<'a>(arguments: &'a [Argument], position: usize, name: &str) -> Option<&'a Expr> {
    let named = arguments.iter().find(|argument| argument.name.as_deref() == Some(name));

    named.or_else(|| arguments.get(position).filter(|argument| argument.name.is_none())).map(|argument| &argument.value)
}

pub fn final_exceptions(project: &Project, expression: &Expr, scope: &str) -> Vec<Option<String>> {
    match &expression.node {
        Node::Method { name, arguments, .. } if name == "withNonRetryableExceptions" => {
            arguments.first().map_or_else(Vec::new, |argument| names(project, &argument.value, scope))
        }
        Node::Method { owner, .. } => final_exceptions(project, owner, scope),
        _ => vec![],
    }
}

fn names(project: &Project, value: &Expr, scope: &str) -> Vec<Option<String>> {
    match &value.node {
        Node::Array(items) => items.iter().map(|item| item.as_ref().and_then(|item| project.text(&item.value, scope).ok())).collect(),
        _ => vec![None],
    }
}
