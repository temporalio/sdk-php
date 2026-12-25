use crate::sdk::method::{Form, Method};
use crate::sdk::returned::returned;
use twa_ir::effect::{Effect, Read};
use twa_ir::graph::Constant;
use twa_ir::value::Content;

pub const GET_LAST_COMPLETION_RESULT: Method = Method::new(
    "Temporal\\Workflow::getLastCompletionResult",
    |operands| {
        let mut result = returned(operands.first());
        result.join(&Content::constant(Constant::Null), &mut vec![]);

        Effect { reads: vec![Read::Input], ..Effect::pure(result) }
    },
    Form::Value(|_| "Opaque".into()),
);
