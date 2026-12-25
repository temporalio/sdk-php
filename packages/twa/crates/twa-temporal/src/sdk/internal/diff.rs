use crate::sdk::effects::instance;
use crate::sdk::method::Method;

pub const DIFF: Method = Method::value("Temporal\\Internal\\Support\\Diff::__construct", |_| instance("Temporal\\Internal\\Support\\Diff"));
