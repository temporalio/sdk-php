use crate::types::text;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::metadata::version_constraint::VersionConstraint;
use mago_php_version::PHPVersion;
use mago_prelude::Prelude;

const GET_ITERATOR: &str = "getiterator";
const ITERATOR: &str = "iterator";
const ITERATOR_OF_PHP: &str = "internaliterator";
const MINORS: std::ops::RangeInclusive<u32> = 2..=6;

pub fn functions(prelude: &Prelude) -> Vec<String> {
    let functions = prelude.metadata.function_likes.iter().filter(|((class, _), _)| class.is_empty());

    functions.map(|((_, name), function)| line(&name.to_string(), function, &[&function.version_constraint])).collect()
}

pub fn methods(prelude: &Prelude) -> Vec<String> {
    let methods = prelude.metadata.function_likes.iter().filter(|((class, _), function)| !class.is_empty() && function.method_metadata.is_some());

    let owner = |class| prelude.metadata.class_likes.get(class).map(|class| &class.version_constraint);

    methods
        .map(|((class, name), function)| {
            let constraints: Vec<_> = owner(class).into_iter().chain([&function.version_constraint]).collect();

            line(&format!("{class}::{name}"), function, &constraints)
        })
        .collect()
}

fn line(name: &str, function: &FunctionLikeMetadata, constraints: &[&VersionConstraint]) -> String {
    let is_static = function.method_metadata.as_ref().is_some_and(|method| method.is_static);
    let declared = function.return_type_declaration_metadata.as_ref().or(function.return_type_metadata.as_ref());
    let marks = format!("-{}{}v{}", mark(function.flags.is_pure(), 'p'), mark(is_static, 's'), minors(constraints));
    let columns = [name.to_ascii_lowercase(), marks, result(name, &text(declared))];

    columns.into_iter().chain(function.parameters.iter().map(parameter)).collect::<Vec<_>>().join("\t")
}

fn result(name: &str, declared: &str) -> String {
    let is_of_php = declared == ITERATOR && name.ends_with(GET_ITERATOR);

    if is_of_php { ITERATOR_OF_PHP.into() } else { declared.to_owned() }
}

fn minors(constraints: &[&VersionConstraint]) -> String {
    let is_there = |minor: &u32| constraints.iter().all(|constraint| constraint.allows_version(PHPVersion::new(8, *minor, 0)));

    MINORS.filter(is_there).map(|minor| minor.to_string()).collect()
}

fn mark(applies: bool, mark: char) -> String {
    if applies { mark.into() } else { String::new() }
}

fn parameter(parameter: &FunctionLikeParameterMetadata) -> String {
    let name = parameter.name.0.to_string();
    let marks = [
        mark(parameter.flags.is_by_reference(), '&'),
        mark(parameter.flags.is_variadic(), '+'),
        mark(parameter.flags.has_default(), '?'),
        mark(parameter.type_metadata.as_ref().is_some_and(|kind| kind.type_union.has_callable()), '@'),
    ];

    format!("{}:{}:{}", name.trim_start_matches('$'), text(parameter.type_declaration_metadata.as_ref()), marks.concat())
}
