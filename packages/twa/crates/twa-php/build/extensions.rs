use crate::index;
use mago_database::DatabaseReader;
use mago_prelude::Prelude;
use mago_span::Span;

const SUFFIX: &str = ".php";
const TYPE_OF_CLASS_CONSTANT: &str = "mixed";

pub fn extension(prelude: &Prelude, span: &Span) -> String {
    let file = prelude.database.get_ref(&span.file_id).unwrap();
    let name = String::from_utf8_lossy(&file.name);

    name.rsplit('/').next().and_then(|name| name.strip_suffix(SUFFIX)).unwrap_or_default().to_owned()
}

pub fn functions(prelude: &Prelude) -> Vec<String> {
    let functions = prelude.metadata.function_likes.iter();

    functions
        .map(|((class, name), function)| {
            let name = if class.is_empty() { name.to_string() } else { format!("{class}::{name}") };

            format!("{}\t{}", name.to_ascii_lowercase(), extension(prelude, &function.span))
        })
        .collect()
}

pub fn constants(prelude: &Prelude) -> Vec<String> {
    let constants = prelude.metadata.constants.values();

    constants.map(|constant| format!("{}\t{}\t{}", constant.name, extension(prelude, &constant.span), index::kind(prelude, constant))).collect()
}

pub fn class_constants(prelude: &Prelude) -> Vec<String> {
    let mut all = vec![];
    for class in prelude.metadata.class_likes.values() {
        for name in class.constants.keys().chain(class.enum_cases.keys()) {
            all.push(format!("{}::{name}\t{}\t{TYPE_OF_CLASS_CONSTANT}", class.original_name, extension(prelude, &class.span)));
        }
    }

    all
}
