use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const GET_INFO: Method = Method::new("Temporal\\Workflow::getInfo", |_| instance("Temporal\\Workflow\\WorkflowInfo"), Form::Value(|_| "Opaque".into()));
