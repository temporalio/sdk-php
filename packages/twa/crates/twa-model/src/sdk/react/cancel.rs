use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const CANCEL: Method = Method {
    compared: Some(&[0]),
    state: Some(("cancellers", "<<>>")),
    ..Method::new(
        "React\\Promise\\PromiseInterface::cancel",
        |_| Effect { calls: true, ..nothing() },
        Form::Command(|given| format!("[call |-> \"cancelPromise\", promise |-> {}]", given.promise(0))),
    )
};
