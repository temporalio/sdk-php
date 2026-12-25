use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const GET_INPUT: Method =
    Method::new("Temporal\\Workflow::getInput", |_| instance("Temporal\\DataConverter\\ValuesInterface"), Form::Value(|_| "Opaque".into()));
