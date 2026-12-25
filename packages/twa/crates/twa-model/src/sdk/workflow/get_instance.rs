use crate::sdk::effects::anything;
use crate::sdk::method::{Form, Method};

pub const GET_INSTANCE: Method = Method::new("Temporal\\Workflow::getInstance", |_| anything(), Form::Value(|_| "[object |-> 1]".into()));
