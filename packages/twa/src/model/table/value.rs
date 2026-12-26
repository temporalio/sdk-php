use std::fmt::Display;

pub type Field = (&'static str, String);

pub fn text(value: &str) -> String {
    format!("\"{value}\"")
}

pub fn boolean(value: bool) -> String {
    if value { "TRUE" } else { "FALSE" }.to_string()
}

pub fn set<T: Display>(items: impl IntoIterator<Item = T>) -> String {
    format!("{{{}}}", joined(items, ", "))
}

pub fn sequence<T: Display>(items: impl IntoIterator<Item = T>) -> String {
    format!("<<{}>>", joined(items, ",\n    "))
}

pub fn record(fields: &[(&str, String)]) -> String {
    let fields = fields.iter();
    let fields = fields.map(|(name, value)| format!("{name} |-> {value}"));
    format!("[{}]", joined(fields, ", "))
}

fn joined<T: Display>(items: impl IntoIterator<Item = T>, between: &str) -> String {
    let items = items.into_iter().map(|item| item.to_string());
    items.collect::<Vec<_>>().join(between)
}
