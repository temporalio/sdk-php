use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const APPLICATION_FAILURE: Method =
    Method::value("Temporal\\Exception\\Failure\\ApplicationFailure::__construct", |_| instance("Temporal\\Exception\\Failure\\ApplicationFailure"));
