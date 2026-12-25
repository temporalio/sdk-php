use std::borrow::Cow;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Name, Nothing, Register, Routine, Slot};

const TAG: &str = "class";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Variable {
    Slot(Slot),
    Register(Register),
}

pub(super) fn routine(name: &Name, context: ContextId) -> String {
    let is_part = |character: char| character.is_ascii_alphanumeric() || character == '_';
    let part = name.rsplit(|character| !is_part(character)).find(|part| part.starts_with(|first: char| first.is_ascii_alphabetic()));

    format!("{}_{}", part.unwrap_or("routine"), context.0)
}

pub(super) fn entry(name: &Name, context: ContextId) -> String {
    format!("{}_0", routine(name, context))
}

pub(super) fn variable(routine: &Routine<Nothing>, variable: Variable) -> String {
    match variable {
        Variable::Register(register) => format!("r{register}"),
        Variable::Slot(slot) if is_identifier(&routine.slots[slot]) && !is_generated(&routine.slots[slot]) => routine.slots[slot].to_string(),
        Variable::Slot(slot) => format!("s{slot}"),
    }
}

pub(super) fn given(routine: &Routine<Nothing>) -> Vec<Slot> {
    let mut given: Vec<_> = routine.captures.iter().chain(&routine.parameters).map(|parameter| parameter.slot).collect();
    if let Some(receiver) = routine.receiver.filter(|receiver| !given.contains(receiver)) {
        given.insert(0, receiver);
    }

    given
}

fn is_generated(name: &str) -> bool {
    name.starts_with(['r', 's']) && name[1..].chars().all(|character| character.is_ascii_digit())
}

fn is_identifier(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name.chars().all(|character| character.is_ascii_alphanumeric() || character == '_')
        && name.chars().any(|character| character.is_ascii_lowercase())
}

pub(super) fn field(name: &str) -> String {
    let name = own_field(name);

    if is_identifier(&name) { format!(".{name}") } else { format!("[{}]", text(name.as_bytes())) }
}

fn own_field(name: &str) -> Cow<'_, str> {
    let is_like_the_tag = name.strip_prefix(TAG).is_some_and(|rest| rest.chars().all(|character| character == '_'));

    if is_like_the_tag { format!("{name}_").into() } else { name.into() }
}

pub(crate) fn object<'a>(class: &str, fields: impl IntoIterator<Item = (&'a str, String)>) -> String {
    let fields = fields.into_iter().map(|(name, value)| (own_field(name), value));
    let (plain, others): (Vec<_>, Vec<_>) = fields.partition(|(name, _)| is_identifier(name));
    let tag = [format!("{TAG} |-> {}", text(class.as_bytes()))];
    let plain: Vec<_> = tag.into_iter().chain(plain.into_iter().map(|(name, value)| format!("{name} |-> {value}"))).collect();
    let mut record = format!("[{}]", plain.join(", "));
    for (name, value) in others {
        record = format!("({} :> {value}) @@ {record}", text(name.as_bytes()));
    }

    record
}

pub(crate) fn text(bytes: &[u8]) -> String {
    let Ok(text) = std::str::from_utf8(bytes) else { return "Opaque".into() };
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            '\u{c}' => quoted.push_str("\\f"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');

    quoted
}
