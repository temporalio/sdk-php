use crate::sdk::effects::{later, promised};
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const RESOLVE: Method = Method::new(
    "Temporal\\Promise::resolve",
    |operands| match operands {
        [value] if !value.has_objects() => Effect { result: promised(value.clone()), ..later(&[]) },
        _ => later(&[]),
    },
    Form::Command(|given| format!("[call |-> \"resolved\", value |-> {}]", given.operand(0))),
);
