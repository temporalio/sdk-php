use crate::sdk::effects::{promised, sending};
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;

pub const SIDE_EFFECT: Method = Method::new(
    "Temporal\\Workflow::sideEffect",
    |operands| Effect { result: promised(operands[0].clone()), ..sending("SideEffect") },
    Form::Command(|given| format!("[call |-> \"sideEffect\", value |-> IF Recorded({}) THEN Null ELSE {}]", given.state, given.operand(0))),
)
.takes(|| vec![Take::Result(0)])
.compares(&[]);
