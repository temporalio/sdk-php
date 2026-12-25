use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const GET_CURRENT_CONTEXT: Method =
    Method::new("Temporal\\Workflow::getCurrentContext", |_| instance("Temporal\\Internal\\Workflow\\ScopeContext"), Form::Value(|_| "Opaque".into()));
