use crate::sdk::effects::{later, promised};
use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::{Content, Kinds};

pub const GET_VERSION: Method = Method::command("Temporal\\Workflow::getVersion", |_| Effect {
    result: promised(Content::any_of(Kinds::INT)),
    sends: Some("GetVersion".into()),
    ..later(&[])
})
.compares(&[0, 1, 2]);
