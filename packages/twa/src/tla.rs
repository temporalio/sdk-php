use crate::unknown_data::is_unknown;
use serde_json::{Number, Value};

pub const KEYWORDS: &str = "ACTION ALIAS ASSUME ASSUMPTION AXIOM BY CASE CHECK_DEADLOCK CHOOSE CONSTANT CONSTANTS COROLLARY DEF DEFINE DEFS DOMAIN \
    ELSE ENABLED EXCEPT EXTENDS HAVE HIDE IF IN INIT INSTANCE LAMBDA LEMMA LET LOCAL MODULE NEW NEXT OBVIOUS OMITTED ONLY OTHER PICK PROOF \
    PROPOSITION PROVE QED RECURSIVE SPECIFICATION STATE SUBSET SUFFICES SYMMETRY TAKE TEMPORAL THEN THEOREM UNCHANGED UNION USE VARIABLE \
    VARIABLES VIEW WITH WITNESS";

const ENCODED: &str = "U_";

pub fn is_identifier(name: &str) -> bool {
    let mut symbols = name.chars();
    let fairness = name.starts_with("WF_") || name.starts_with("SF_");

    !fairness && symbols.next().is_some_and(|first| first.is_ascii_alphabetic()) && symbols.all(|symbol| symbol.is_ascii_alphanumeric() || symbol == '_')
}

pub fn identifier(name: &str) -> String {
    if is_identifier(name) && !name.starts_with(ENCODED) {
        return name.into();
    }

    format!("{ENCODED}{}", name.bytes().map(|byte| format!("{byte:02x}")).collect::<String>())
}

pub const LARGEST_INTEGER: i64 = 2_147_483_647;

pub fn without_floats(value: &Value) -> Value {
    match value {
        Value::Number(number) if number.is_f64() => Value::Null,
        Value::Array(items) => items.iter().map(without_floats).collect(),
        Value::Object(fields) => Value::Object(fields.iter().map(|(name, item)| (name.clone(), without_floats(item))).collect()),
        other => other.clone(),
    }
}

pub fn outside_the_model(value: &Value) -> Option<Number> {
    match value {
        Value::Number(number) if !number.as_i64().is_some_and(|integer| (-LARGEST_INTEGER..=LARGEST_INTEGER).contains(&integer)) => Some(number.clone()),
        Value::Array(items) => items.iter().find_map(outside_the_model),
        Value::Object(fields) => fields.iter().find_map(|(name, item)| outside_the_model(&integer_key(name)).or_else(|| outside_the_model(item))),
        _ => None,
    }
}

pub fn integer_key(name: &str) -> Value {
    match name.parse::<i64>() {
        Ok(number) if number.to_string() == name => number.into(),
        _ => Value::Null,
    }
}

pub fn string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "\\r");

    format!("\"{escaped}\"")
}

pub fn literal(value: &Value) -> String {
    match value {
        Value::Null => "Null".into(),
        Value::Bool(value) => boolean(*value).into(),
        Value::Number(number) if number.as_i64().is_some_and(i64::is_negative) => format!("({number})"),
        Value::Number(number) if number.is_f64() => "Opaque".into(),
        Value::Number(number) => number.to_string(),
        Value::String(value) => string(value),
        Value::Array(items) => sequence(items.iter().enumerate().map(|(key, item)| entry(&key.to_string(), &literal(item)))),
        value if is_unknown(value) => "Opaque".into(),
        Value::Object(fields) => sequence(fields.iter().map(|(name, item)| entry(&key(name), &literal(item)))),
    }
}

pub fn key(name: &str) -> String {
    match integer_key(name) {
        Value::Null => string(name),
        number => literal(&number),
    }
}

pub fn boolean(value: bool) -> &'static str {
    if value { "TRUE" } else { "FALSE" }
}

pub fn entry(key: &str, value: &str) -> String {
    format!("Entry({key}, {value})")
}

pub fn sequence(items: impl IntoIterator<Item = String>) -> String {
    format!("<<{}>>", items.into_iter().collect::<Vec<_>>().join(", "))
}

pub fn set(items: impl IntoIterator<Item = String>) -> String {
    format!("{{{}}}", items.into_iter().collect::<Vec<_>>().join(", "))
}

pub fn record<N: AsRef<str>>(fields: &[(N, String)]) -> String {
    let fields: Vec<_> = fields.iter().map(|(name, value)| format!("{} |-> {value}", identifier(name.as_ref()))).collect();

    format!("[{}]", fields.join(", "))
}

pub fn fields<N: AsRef<str>>(fields: &[(N, String)]) -> String {
    if fields.is_empty() { "<<>>".into() } else { record(fields) }
}
