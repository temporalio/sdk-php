use crate::stubs::extension;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::ttype::TType;
use mago_prelude::Prelude;

const EXTENSIONS: [&str; 12] = ["bcmath", "core", "ctype", "date", "hash", "intl", "json", "mbstring", "pcre", "random", "spl", "standard"];
const RESULTS: [&str; 6] = ["int", "string", "bool", "float", "true", "false"];
const CALLABLE: &str = "callable(";
const ANY_ARRAY: &str = "array<array-key, mixed>";

pub fn table(prelude: &Prelude) -> Vec<String> {
    let functions = prelude.metadata.function_likes.iter().filter(|((class, name), _)| class.is_empty() && !name.to_string().contains('\\'));

    functions.map(|((_, name), function)| line(prelude, &name.to_string(), function)).collect()
}

fn line(prelude: &Prelude, name: &str, function: &FunctionLikeMetadata) -> String {
    let is_known = EXTENSIONS.contains(&extension(prelude, &function.span.file_id).as_str());
    let columns = [name.into(), result(function), mark(is_known, "known"), mark(function.flags.is_pure(), "pure")];

    columns.into_iter().chain(function.parameters.iter().enumerate().flat_map(parameter)).collect::<Vec<_>>().join(" ")
}

fn mark(applies: bool, mark: &str) -> String {
    if applies { mark.into() } else { "-".into() }
}

fn result(function: &FunctionLikeMetadata) -> String {
    let declared = function.return_type_declaration_metadata.as_ref().map(text).unwrap_or_default();

    match declared.as_str() {
        ANY_ARRAY => "array".into(),
        simple if RESULTS.contains(&simple) => simple.into(),
        _ => "mixed".into(),
    }
}

fn text(kind: &TypeMetadata) -> String {
    kind.type_union.get_id().to_string()
}

fn parameter((position, parameter): (usize, &FunctionLikeParameterMetadata)) -> Vec<String> {
    let rest = if parameter.flags.is_variadic() { "+" } else { "" };
    let name = parameter.name.0.to_string();
    let place = format!("{position}{rest}:{}", name.trim_start_matches('$'));
    let kind = parameter.type_metadata.as_ref();
    let is_callback = kind.is_some_and(|kind| kind.type_union.has_callable());
    let has_callbacks = !is_callback && kind.is_some_and(|kind| text(kind).contains(CALLABLE));
    let marks = [(parameter.flags.is_by_reference(), "&"), (is_callback, "@"), (has_callbacks, "*")];

    marks.into_iter().filter(|(applies, _)| *applies).map(|(_, mark)| format!("{mark}{place}")).collect()
}
