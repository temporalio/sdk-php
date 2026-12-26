use super::types::{atoms, is_closure};
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::ttype::atomic::TAtomic;

pub fn takes_a_function(parameter: &FunctionLikeParameterMetadata) -> bool {
    let mut kinds = kinds(parameter);
    kinds.any(|atomic| matches!(atomic, TAtomic::Callable(callable) if !callable.is_closure()))
}

pub fn takes_a_closure(parameter: &FunctionLikeParameterMetadata) -> bool {
    kinds(parameter).any(is_closure)
}

fn kinds(parameter: &FunctionLikeParameterMetadata) -> impl Iterator<Item = &TAtomic> {
    let documented = parameter.type_metadata.iter();
    let kinds = documented.chain(&parameter.type_declaration_metadata);
    kinds.flat_map(|metadata| atoms(&metadata.type_union))
}

pub fn position(
    parameters: &[FunctionLikeParameterMetadata],
    index: usize,
    name: Option<&[u8]>,
) -> Option<usize> {
    let variadic = parameters
        .iter()
        .position(|parameter| parameter.flags.is_variadic());
    match name {
        Some(name) => {
            let mut names = parameters
                .iter()
                .map(|parameter| parameter.name.0.as_bytes());
            let is_named = |parameter: &[u8]| parameter.strip_prefix(b"$") == Some(name);
            names.position(is_named).or(variadic)
        }
        None => Some(variadic.map_or(index, |last| last.min(index))),
    }
}
