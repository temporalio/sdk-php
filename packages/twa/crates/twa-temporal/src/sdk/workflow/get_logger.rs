use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const GET_LOGGER: Method = Method::value("Temporal\\Workflow::getLogger", |_| instance("Psr\\Log\\LoggerInterface"));
