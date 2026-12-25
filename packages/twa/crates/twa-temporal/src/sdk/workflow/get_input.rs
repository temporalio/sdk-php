use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const GET_INPUT: Method = Method::value("Temporal\\Workflow::getInput", |_| instance("Temporal\\DataConverter\\ValuesInterface"));
