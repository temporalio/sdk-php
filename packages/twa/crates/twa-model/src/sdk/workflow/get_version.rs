use crate::sdk::effects::{later, promised};
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::value::{Content, Kinds};

pub const GET_VERSION: Method = Method::new(
    "Temporal\\Workflow::getVersion",
    |_| Effect { result: promised(Content::any_of(Kinds::INT)), sends: Some("GetVersion".into()), ..later(&[]) },
    Form::Command(|given| {
        let [change, minimum, maximum] = given.operands else { unreachable!("the operands of a version") };

        format!("[call |-> \"getVersion\", change |-> {change}, minimum |-> {minimum}, maximum |-> {maximum}]")
    }),
)
.compares(&[0, 1, 2]);
