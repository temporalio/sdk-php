use crate::ast::{Argument, At, Expr, Hint, Parameter};
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type};
use std::rc::Rc;

pub fn is_detached_type() -> Type {
    Kind::Bool.into()
}

pub fn is_detached(compiler: &mut Compiler, owner: &Expr, frame: &Rc<Frame>) -> Result<String> {
    let scope = compiler.expression(owner, frame)?;

    Ok(format!("{}.scopes[{scope}.scope].detached", compiler.state()))
}

pub fn on_cancel_type(scope: &Type) -> Type {
    scope.clone()
}

pub fn on_cancel(compiler: &mut Compiler, owner: &Expr, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let place = compiler.slot(frame, "scope");
    let scope = compiler.expression(owner, frame)?;
    compiler.store(&place, &scope, at)?;
    let [callback] = arguments else { return unsupported(at, "callback of onCancel()") };
    let closure = compiler.types.of(&callback.value, &frame.environment)?.closure().cloned();
    let Some(function) = closure
        .map(|closure| closure.function.clone())
        .filter(|function| !function.is_generator() && function.parameters.len() < 2 && function.parameters.iter().all(takes_no_reason))
    else {
        return unsupported(at, "callback of onCancel()");
    };
    let (handler, runs) = compiler.promise_callback(&callback.value, &function, &Kind::Never.into(), true, frame)?;
    if runs {
        let scope = format!("{}.scope", compiler.load(&place));
        compiler.call("onCancel", vec![("scope", scope), ("handler", handler)], frame, at)?;
    }

    Ok(compiler.load(&place))
}

fn takes_no_reason(parameter: &Parameter) -> bool {
    let is_nullable = |hint: &Hint| matches!(hint, Hint::Nullable(inner) if matches!(&**inner, Hint::Name(name) if name == "Throwable"));

    !parameter.by_reference && !parameter.variadic && parameter.hint.as_ref().is_none_or(is_nullable)
}
