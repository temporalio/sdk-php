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
    options.limits.has_final_exceptions |= argument(&retry.arguments, 4, "nonRetryableExceptions").is_some_and(|value| !is_empty(value));

    Ok(options)
}

fn argument<'a>(arguments: &'a [Argument], position: usize, name: &str) -> Option<&'a Expr> {
    let named = arguments.iter().find(|argument| argument.name.as_deref() == Some(name));

    named.or_else(|| arguments.get(position).filter(|argument| argument.name.is_none())).map(|argument| &argument.value)
}

pub fn has_final_exceptions(expression: &Expr) -> bool {
    match &expression.node {
        Node::Method { name, arguments, .. } if name == "withNonRetryableExceptions" => arguments.first().is_some_and(|argument| !is_empty(&argument.value)),
        Node::Method { owner, .. } => has_final_exceptions(owner),
        _ => false,
    }
}

fn is_empty(value: &Expr) -> bool {
    matches!(&value.node, Node::Array(items) if items.is_empty())
}
