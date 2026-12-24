use crate::ast::{At, Expr, Kind as StatementKind, Node};
use crate::compiler::{CONSTRUCTOR, Compiler, NULL};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Environment, StubOptions, Types, expressions, statements};
use std::collections::HashMap;
use std::rc::Rc;

const MARSHALLER_EXCEPTION: &str = "Temporal\\Exception\\MarshallerException";

pub fn of_property(types: &Types, name: &str, environment: &Rc<Environment>) -> Result<Option<StubOptions>> {
    let class = &environment.class;
    let Some(property) = types.project.property(class, name)?.filter(|property| property.default.is_none() && !property.is_hooked) else {
        return Ok(None);
    };
    if property.is_public && !property.is_readonly {
        return Ok(None);
    }
    let Some(constructor) = types.project.method(class, CONSTRUCTOR)? else { return Ok(None) };
    let is_property = |expression: &Expr| matches!(&expression.node, Node::Property { name: other, .. } if other == name);
    let writes = |expression: &Expr| match &expression.node {
        Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => target.any(&mut |node| is_named(node, name)),
        _ => false,
    };
    let methods = types.project.methods(class)?;
    let count = methods.iter().flat_map(|method| statements(&method.body)).flat_map(expressions).filter(|expression| writes(expression)).count();
    let value = constructor.body.iter().find_map(|statement| match &statement.kind {
        StatementKind::Expression(Expr { node: Node::Assign(target, value), .. }) if is_property(target) => Some(value),
        _ => None,
    });
    let Some(value) = value.filter(|value| count == 1 && !value.any(&mut |node| is_named(node, name))) else { return Ok(None) };
    let constructed = Environment::new(class, types.project.scope(class, &constructor)?, constructor.clone(), HashMap::new(), None);

    types.stub_options(Some(value), &constructed).map(Some)
}

fn is_named(node: &Node, name: &str) -> bool {
    matches!(node, Node::Property { name: other, .. } if other == name)
}

pub fn refuse_cancellation(compiler: &mut Compiler, class: &str, cancellation: i64, frame: &Frame, at: &At) -> Result<String> {
    let reason = tla::string(&format!("Option #{cancellation} is currently not supported"));
    let previous = format!("Throwable({}, {reason}, Null)", compiler.throwable("InvalidArgumentException")?);
    let message = tla::string(&format!("Unable to marshal field `WaitForCancellation` of class {class}."));
    let error = format!("Throwable({}, {message}, {previous})", compiler.throwable(MARSHALLER_EXCEPTION)?);
    compiler.throw(error, frame, at)?;

    Ok(NULL.into())
}
