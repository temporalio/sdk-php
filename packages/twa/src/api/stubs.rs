use crate::ast::{Argument, At, Expr, Node};
use crate::compiler::{Compiler, OPAQUE};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{EXECUTION, Environment, Kind, OperationId, StubOptions, Type, Types, argument};
use std::rc::Rc;

pub fn external(types: &Types, execution: Option<&Expr>, environment: &Rc<Environment>) -> Result<StubOptions> {
    let id = match execution.map(|execution| &execution.node) {
        Some(Node::New { class, arguments }) if class == EXECUTION => argument(arguments, 0, "id"),
        _ => None,
    };
    let is_known = match id {
        Some(id) => types.of(id, environment)?.is_known_text(),
        None => false,
    };
    let id = if is_known { OperationId::Explicit(String::new()) } else { OperationId::Unknown };

    Ok(StubOptions { id, workflow: Some(String::new()), ..StubOptions::default() })
}

pub fn known_external<'e>(types: &Types, owner: &'e Expr, name: &str, environment: &Rc<Environment>) -> Result<Option<&'e Expr>> {
    let Node::Method { owner: stub, name: getter, arguments } = &owner.node else { return Ok(None) };
    if (name, getter.as_str()) != ("getID", "getExecution") || !arguments.is_empty() {
        return Ok(None);
    }
    let kind = types.of(stub, environment)?;

    Ok((kind.kind == Kind::External && !kind.nullable && matches!(kind.options.id, OperationId::Explicit(_))).then_some(&**stub))
}

pub fn options_of(kind: Kind) -> Type {
    Type::opaque(if kind == Kind::Child { "Temporal\\Workflow\\ChildWorkflowOptions" } else { "Temporal\\Activity\\ActivityOptions" })
}

pub fn is_options_getter(name: &str, arguments: &[Argument]) -> bool {
    name == "getOptions" && arguments.is_empty()
}

pub fn child_execution(stub: &Type) -> Type {
    let mut execution = Type::opaque(EXECUTION);
    execution.options.id = stub.options.id.clone();

    execution
}

pub fn child_id<'t>(execution: &'t Type, name: &str) -> Option<&'t str> {
    match &execution.options.id {
        OperationId::Explicit(id) if execution.class.as_deref() == Some(EXECUTION) && !execution.nullable && name == "getID" => Some(id),
        _ => None,
    }
}

pub fn get(compiler: &mut Compiler, owner: &Expr, holder: &Type, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
    if let Some(id) = child_id(holder, name) {
        compiler.expression(owner, frame)?;
        return Ok(Some(tla::string(id)));
    }
    if let Some(stub) = known_external(compiler.types, owner, name, &frame.environment)? {
        return compiler.expression(stub, frame).map(Some);
    }
    if holder.kind == Kind::Activity && holder.class.is_none() && is_options_getter(name, arguments) {
        compiler.expression(owner, frame)?;
        compiler.assume_unknown("the options of the stub", at);
        return Ok(Some(OPAQUE.into()));
    }

    Ok(None)
}
