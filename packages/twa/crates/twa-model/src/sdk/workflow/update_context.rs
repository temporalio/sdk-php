use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::{Content, Kinds};

pub const GET_UPDATE_CONTEXT: Method = Method::new(
    "Temporal\\Workflow::getUpdateContext",
    |_| {
        let mut context = Content::instance("Temporal\\Workflow\\UpdateContext".into());
        context.join(&Content::constant(Constant::Null), &mut vec![]);

        Effect::pure(context)
    },
    Form::Value(|_| "Opaque".into()),
);

pub const GET_UPDATE_ID: Method =
    Method::new("Temporal\\Workflow\\UpdateContext::getUpdateId", |_| Effect::pure(Content::any_of(Kinds::TEXT)), Form::Value(|_| "Opaque".into()));
