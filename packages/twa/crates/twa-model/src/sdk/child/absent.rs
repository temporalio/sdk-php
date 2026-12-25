use crate::sdk::effects::failing;
use crate::sdk::method::{Form, Method};

pub const ABSENT_METHOD: Method = Method::new(
    "absent method of a child workflow",
    |_| failing("BadMethodCallException".into()),
    Form::Command(|given| {
        let [stub, unstarted, started] = given.operands else { unreachable!("the operands of an absent method") };
        let message = format!("IF {}.heap[{stub}.object].id = 0 THEN {unstarted} ELSE {started}", given.state);

        given.misuse("\"BadMethodCallException\"", &message)
    }),
);
