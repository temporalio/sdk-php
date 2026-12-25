pub mod handler;
mod query;
mod signal;
mod update;

use super::given::Given;
use super::method::Method;

pub(super) const METHODS: &[Method] = &[
    query::REGISTER_DYNAMIC_QUERY,
    query::REGISTER_QUERY,
    signal::REGISTER_DYNAMIC_SIGNAL,
    signal::REGISTER_SIGNAL,
    update::REGISTER_DYNAMIC_UPDATE,
    update::REGISTER_UPDATE,
];

const REGISTRY: Option<(&str, &str)> = Some((
    "registry",
    "[signals |-> <<>>, updates |-> <<>>, queries |-> <<>>, order |-> <<>>, dynamicSignal |-> [handlers |-> <<>>, validators |-> <<>>], dynamicUpdate |-> [handlers |-> <<>>, validators |-> <<>>], dynamicQuery |-> <<>>, waiting |-> <<>>]",
));

fn register(kind: &str, name: &str, handlers: &str, validators: &str) -> String {
    format!("[call |-> \"register\", kind |-> \"{kind}\", name |-> {name}, handlers |-> {handlers}, validators |-> {validators}]")
}

fn named(given: &Given, messages: &str, handler: usize) -> String {
    match given.operand(handler) {
        "Null" => "<<>>".into(),
        closure => format!("Registered({closure}, Parameters({closure}), {messages}, {})", given.operand(0)),
    }
}

fn dynamic(given: &Given, messages: &str, handler: usize) -> String {
    match given.operand(handler) {
        "Null" => "<<>>".into(),
        closure => format!("RegisteredForEach({closure}, Parameters({closure}), {messages})"),
    }
}
