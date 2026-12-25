use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const GET_LOGGER: Method = Method::new("Temporal\\Workflow::getLogger", |_| instance("Psr\\Log\\LoggerInterface"), Form::Value(|_| "Opaque".into()));
