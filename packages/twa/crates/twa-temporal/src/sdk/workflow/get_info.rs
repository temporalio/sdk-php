use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const GET_INFO: Method = Method::value("Temporal\\Workflow::getInfo", |_| instance("Temporal\\Workflow\\WorkflowInfo"));
