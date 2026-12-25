use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content, Kinds};

pub(super) fn returned(declared: Option<&Content>) -> Content {
    match declared.and_then(Content::single) {
        Some(Atom::Constant(Constant::Text(text))) => std::str::from_utf8(text).map_or_else(|_| Content::any(), content),
        _ => Content::any(),
    }
}

pub(super) fn content(text: &str) -> Content {
    let (text, is_nullable) = text.strip_prefix('?').map_or((text, false), |text| (text, true));
    let mut content = if is_nullable { Content::constant(Constant::Null) } else { Content::default() };
    for part in text.split('|') {
        content.join(&member(part), &mut vec![]);
    }

    content
}

fn member(text: &str) -> Content {
    match text {
        "int" => Content::any_of(Kinds::INT),
        "float" => Content::any_of(Kinds::FLOAT),
        "string" => Content::any_of(Kinds::TEXT),
        "array" => Content::any_of(Kinds::ARRAY),
        "object" => Content::any_of(Kinds::OBJECT),
        "bool" => Content::bool(),
        "true" => Content::constant(Constant::Bool(true)),
        "false" => Content::constant(Constant::Bool(false)),
        "void" | "null" => Content::constant(Constant::Null),
        class if is_class(class) => Content::instance(class.trim_start_matches('\\').into()),
        _ => Content::any(),
    }
}

fn is_class(text: &str) -> bool {
    let is_word = !matches!(
        text,
        "" | "Generator"
            | "React\\Promise\\PromiseInterface"
            | "mixed"
            | "never"
            | "callable"
            | "iterable"
            | "static"
            | "self"
            | "parent"
            | "datetime"
            | "date"
    );

    is_word && text.chars().all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '\\'))
}
