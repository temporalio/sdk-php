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
