use crate::sdk::effects::{promised, sending};
use crate::sdk::method::Method;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;

pub const NAME: &str = "Temporal\\Workflow::sideEffect";
pub const SIDE_EFFECT: Method =
    Method::command(NAME, |operands| Effect { result: promised(operands[0].clone()), ..sending("SideEffect") }).takes(|| vec![Take::Result(0)]).compares(&[]);
