use crate::sdk::effects::{promised, sending};
use crate::sdk::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

pub const UUID: Method = Method::command("Temporal\\Workflow::uuid", |_| {
    let result = promised(Content::instance("Ramsey\\Uuid\\UuidInterface".into()));

    Effect { result, ..sending("SideEffect") }
})
.compares(&[]);

pub const UUID4: Method = Method { name: "Temporal\\Workflow::uuid4", ..UUID };

pub const UUID7: Method = Method { name: "Temporal\\Workflow::uuid7", ..UUID };
