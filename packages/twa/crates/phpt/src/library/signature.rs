use super::Body;
use super::call::Call;
use super::weak::{self, Type};
use interpreter::host::{Function, Machine, Parameter, Stop};
use interpreter::value::Value;

pub fn function(signature: &'static str, body: Body) -> (&'static str, Function) {
    let (name, parameters) = signature.trim_end_matches(')').split_once('(').unwrap();
    let (types, parameters): (Vec<_>, Vec<_>) = parameters.split(", ").filter(|text| !text.is_empty()).map(parameter).unzip();
    let accepted = parameters.clone();
    let run = move |machine: &mut dyn Machine, arguments: &mut Vec<Option<Value>>| {
        check_count(machine, name, &accepted, arguments.len())?;
        let mut call = Call { machine, name, parameters: &accepted, arguments };
        for index in 0..call.arguments.len() {
            check_argument(&mut call, &types, index)?;
        }

        body(&mut call)
    };

    (name, Function { parameters, body: Box::new(run) })
}

fn parameter(text: &'static str) -> (Type, Parameter) {
    let (declared, is_optional) = text.split_once(" = ").map_or((text, false), |(declared, _)| (declared, true));
    let (kind, name) = declared.rsplit_once(' ').unwrap();
    let is_variadic = name.contains("...");
    let by_reference = name.contains('&');

    (Type::read(kind), Parameter { name: name.trim_start_matches(['&', '.', '$']), by_reference, is_optional: is_optional || is_variadic, is_variadic })
}

fn check_count(machine: &mut dyn Machine, name: &str, parameters: &[Parameter], given: usize) -> Result<(), Stop> {
    let least = parameters.iter().filter(|parameter| !parameter.is_optional).count();
    let most = if parameters.iter().any(|parameter| parameter.is_variadic) { usize::MAX } else { parameters.len() };
    let (bound, limit) = match given {
        given if given < least => (if least == most { "exactly" } else { "at least" }, least),
        given if given > most => (if least == most { "exactly" } else { "at most" }, most),
        _ => return Ok(()),
    };
    let plural = if limit == 1 { "" } else { "s" };

    Err(machine.raise("ArgumentCountError", &format!("{name}() expects {bound} {limit} argument{plural}, {given} given")))
}

fn check_argument(call: &mut Call, types: &[Type], index: usize) -> Result<(), Stop> {
    let place = index.min(types.len() - 1);
    let Some(value) = call.arguments[index].take() else {
        if call.parameters[place].is_optional {
            return Ok(());
        }
        return Err(call.argument_error("ArgumentCountError", index, "not passed"));
    };
    call.arguments[index] = Some(weak::accepted(call, types[place], index, value)?);

    Ok(())
}
