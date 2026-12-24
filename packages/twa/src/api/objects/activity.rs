use super::{Receiver, unsupported_method};
use crate::api;
use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::types::{Environment, Kind, Type, Types};
use std::rc::Rc;

pub fn result(types: &Types, call: &Call, receiver: &Receiver, environment: &Rc<Environment>) -> Result<Type> {
    let &Call { at, name, arguments } = call;
    let &Receiver { holder, .. } = receiver;
    Ok(match &holder.class {
        None if api::stubs::is_options_getter(name, arguments) && holder.classes.is_empty() => api::stubs::options_of(holder.kind),
        None if holder.classes.iter().any(String::is_empty) => {
            return Err(Error::at(at, format!("Unsupported method {name}() of a typed or an untyped activity stub")));
        }
        None if !holder.classes.is_empty() => {
            let mut result = Type::from(Kind::Never);
            for class in &holder.classes {
                result = result.join(types.activity_result(at, class, name)?);
            }
            result
        }
        None => types.declared_result(arguments, 2, environment)?,
        Some(class) => types.activity_result(at, class, name)?,
    })
}

pub fn translate(compiler: &mut Compiler, call: &Call, receiver: &Receiver, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, name, arguments } = call;
    let &Receiver { owner, holder } = receiver;
    match &holder.class {
        None if !holder.classes.is_empty() => {
            let stub = compiler.slot(frame, "stub");
            let value = compiler.expression(owner, frame)?;
            compiler.store(&stub, &value, at)?;
            compiler.call_one_of(&holder.classes, &stub, (name, arguments), &holder.options, frame, at)
        }
        Some(class) => compiler.call_activity(class, name, arguments, &holder.options, frame, at),
        None if name == "execute" && holder.options.local => unsupported(at, "untyped activity stub with LocalActivityOptions"),
        None if name == "execute" => compiler.execute_activity(arguments, holder.options.clone(), kind, frame, at),
        _ => unsupported_method(call, receiver),
    }
}
