use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const CANCELED_FAILURE: Method =
    Method::value("Temporal\\Exception\\Failure\\CanceledFailure::__construct", |_| instance("Temporal\\Exception\\Failure\\CanceledFailure"));
