use crate::ast::{Argument, At, Expr, Function, Node};
use crate::compiler::{Compiler, NULL, into, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Environment, Kind, Type, Types, argument, settled, settled_item};
use std::rc::Rc;

pub fn cancel_type() -> Type {
    Kind::Null.into()
}

pub fn cancel(compiler: &mut Compiler, owner: &Expr, holder: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
    let promise = compiler.expression(owner, frame)?;
    compiler.add_field("cancellers", "<<>>");
    let promise = compiler.promise(promise, holder);

    compiler.call("cancelPromise", vec![("promise", promise)], frame, at)
}

pub fn map_type(types: &Types, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
    Ok(Type::promise(Type::list(Some(types.result(arguments.get(1).map(|argument| &argument.value), environment)?))))
}

pub fn map(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let Some(list) = arguments.first().map(|argument| &argument.value) else { return unsupported(at, "call without arguments") };
    let kind = compiler.expression_type(list, &frame.environment)?;
    let value = compiler.values(&arguments[..1], frame)?.remove(0);
    let (_, promises, value) = compiler.promise_list("map", &kind, &value, frame, at)?;
    let Some(callback) = arguments.get(1).map(|callback| &callback.value) else { return unsupported(at, "missing callback of Promise::map()") };
    let closure = compiler.types.of(callback, &frame.environment)?.closure().cloned();
    let Some(function) = closure.map(|closure| closure.function.clone()).filter(|function| takes_values(function, 1)) else {
        return unsupported(at, "callback of Promise::map()");
    };
    let success = compiler.promise_callback(callback, &function, &item(list, &kind), false, frame)?.0;

    compiler.call("map", vec![("promises", promises), ("success", success), ("keys", format!("Keys({value})"))], frame, at)
}

pub fn reduce_type(types: &Types, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
    let initial = argument(arguments, 2, "initial").map_or_else(|| Ok(Kind::Null.into()), |initial| types.of(initial, environment))?;

    Ok(Type::promise(settled(initial).join(types.result(arguments.get(1).map(|argument| &argument.value), environment)?)))
}

pub fn reduce(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let Some(list) = arguments.first().map(|argument| &argument.value) else { return unsupported(at, "call without arguments") };
    let kind = compiler.expression_type(list, &frame.environment)?;
    let value = compiler.values(&arguments[..1], frame)?.remove(0);
    compiler.listed_item("reduce", &kind, at)?;
    let Some(callback) = argument(arguments, 1, "reduce") else { return unsupported(at, "missing callback of Promise::reduce()") };
    let closure = compiler.types.of(callback, &frame.environment)?.closure().cloned();
    let Some(closure) = closure.filter(|closure| takes_values(&closure.function, 4)) else {
        return unsupported(at, "callback of Promise::reduce()");
    };
    let initial = argument(arguments, 2, "initial");
    let first = initial.map_or_else(|| Ok(Kind::Null.into()), |initial| compiler.types.of(initial, &frame.environment))?;
    let is_promise = first.is(&[Kind::Promise, Kind::Scope]);
    if !is_promise && !compiler.types.is_value(&first)? || first.nullable && is_promise {
        return unsupported(at, "initial value of Promise::reduce()");
    }
    let started = if is_promise { first.element_or_mixed() } else { first };
    let carry = started.join(compiler.types.returned_value(&closure)?);
    let function = &closure.function;
    for (parameter, given) in function.parameters.iter().zip([carry, item(list, &kind), Kind::Int.into(), Kind::Int.into()]) {
        compiler.check_callback(parameter, &given, frame)?;
        compiler.types.learn_parameter(function, parameter, given)?;
    }
    let place = compiler.slot(frame, "list");
    compiler.store(&place, &value, at)?;
    let initial = initial.map_or_else(|| Ok(NULL.into()), |initial| compiler.expression(initial, frame))?;
    let values = format!("Append(Values({}), {initial})", compiler.load(&place));
    let place = compiler.slot(frame, "values");
    compiler.store(&place, &values, at)?;
    let reducer = compiler.expression(callback, frame)?;
    let captured = compiler.captured_names(function, frame)?;
    let names = tla::sequence(function.parameters.iter().map(|parameter| tla::string(&into(parameter, &captured))));
    let operation = vec![("values", compiler.load(&place)), ("reducer", format!("([into |-> \"\"] @@ {reducer})")), ("names", names)];

    compiler.call("reduce", operation, frame, at)
}

fn takes_values(function: &Function, count: usize) -> bool {
    !function.is_generator() && function.parameters.len() <= count && !function.parameters.iter().any(|parameter| parameter.by_reference || parameter.variadic)
}

fn item(list: &Expr, kind: &Type) -> Type {
    match &list.node {
        Node::Array(items) if items.is_empty() => Kind::Never.into(),
        _ => settled_item(kind),
    }
}
