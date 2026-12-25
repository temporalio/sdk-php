use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};

pub const MAIN: Method = Method::new("main", |_| nothing(), Form::Main);
