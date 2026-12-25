use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const NOW: Method = Method::value("Temporal\\Workflow::now", |_| instance("DateTimeImmutable"));
