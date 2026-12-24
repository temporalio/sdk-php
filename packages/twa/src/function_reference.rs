use crate::ast::{Expr, Function, Node, Shape};
use crate::prelude::{applied, arrow};

const ACCEPTS_EACH_TYPE: [&str; 8] = ["boolval", "is_array", "is_bool", "is_float", "is_int", "is_null", "is_numeric", "is_string"];

pub fn function_reference(target: &Expr) -> Option<Function> {
    let name = match &target.node {
        Node::String(name) if ACCEPTS_EACH_TYPE.contains(&name.to_ascii_lowercase().as_str()) => name,
        _ => return None,
    };
    let Node::Closure(closure) = arrow(&target.at, "", 1, |arguments| applied(target, arguments).unwrap_or(Node::Null)) else { return None };

    Some(Function { name: name.clone(), ..Function::clone(&closure) })
}

pub fn refuses_count(function: &Function, count: usize) -> bool {
    function.shape == Shape::Arrow && !function.name.is_empty() && count != 1
}
