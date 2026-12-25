use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::ttype::TType;

const NOTHING_KNOWN: &str = "mixed";

pub fn text(declared: Option<&TypeMetadata>) -> String {
    let Some(declared) = declared else { return NOTHING_KNOWN.into() };
    let mut all: Vec<_> = declared.type_union.types.iter().flat_map(|atomic| names(&atomic.get_id().to_string())).collect();
    all.sort();
    all.dedup();

    all.join(",")
}

fn names(id: &str) -> Vec<String> {
    match id.split_once(" extends ") {
        Some((template, bound)) if template.starts_with('\'') => bound.split('|').map(name).collect(),
        _ => vec![name(id)],
    }
}

fn name(id: &str) -> String {
    let start = id.find(['<', '(', '{']).unwrap_or(id.len());

    id[..start].trim_start_matches('\\').to_ascii_lowercase()
}
