use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub const AWAIT: Method = Method { awaits: true, compared: Some(&[0]), ..Method::command("Temporal\\Workflow::await", later) };
