use crate::types::{Kind, Type};

const PROMISE: &str = "React\\Promise\\PromiseInterface";
const ITERATORS: [&str; 3] = ["Generator", "Iterator", "Traversable"];

pub fn names_awaitable(class: &str) -> bool {
    class == PROMISE || ITERATORS.contains(&class)
}

pub fn awaitable_test(kind: &Type, class: &str) -> Option<bool> {
    match kind.kind {
        _ if kind.nullable => None,
        Kind::Promise => Some(class == PROMISE),
        Kind::Generator => Some(class != PROMISE),
        _ => None,
    }
}
