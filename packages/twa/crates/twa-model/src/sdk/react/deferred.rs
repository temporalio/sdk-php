use crate::sdk::effects::instance;
use crate::sdk::method::{Form, Method};

pub const DEFERRED: Method =
    Method::new("React\\Promise\\Deferred::__construct", |_| instance("React\\Promise\\Deferred"), Form::Command(|_| "[call |-> \"deferred\"]".into()));
