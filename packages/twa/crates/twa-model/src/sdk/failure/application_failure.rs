use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const APPLICATION_FAILURE: Method = Method::new(
    "Temporal\\Exception\\Failure\\ApplicationFailure::__construct",
    |_| instance("Temporal\\Exception\\Failure\\ApplicationFailure"),
    Form::Value(|given| {
        let [message, kind, is_final, ..] = given.operands else { unreachable!("the operands of an application failure") };
        let is_unknown = format!("{message} = Opaque \\/ {kind} = Opaque \\/ {is_final} = Opaque");
        let text = format!("IF {is_unknown} THEN Opaque ELSE ApplicationMessage({kind}, {message}, {is_final})");
        let error = format!("Throwable(\"ApplicationFailure\", {text}, {})", given.operand(4));

        format!("Described({error}, [originalMessage |-> {message}, type |-> {kind}, nonRetryable |-> {is_final}])")
    }),
);
