use crate::sdk::effects::{later, promised};
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const RESOLVE: Method = Method::command("Temporal\\Promise::resolve", |operands| match operands {
    [value] if !value.has_objects() => Effect { result: promised(value.clone()), ..later(&[]) },
    _ => later(&[]),
});
