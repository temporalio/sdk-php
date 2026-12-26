pub const LOST_OPERATION: &str =
    "the workflow ends while an operation still runs, and no code waits for it";
pub const RUNNING_HANDLER: &str = "the workflow ends while a handler still runs";
pub const WHILE: &str = "the workflow ends while";
pub const CANCELLED_CLEANUP: &str =
    "the cleanup after a cancel cannot start, because its scope is cancelled";
pub const NOT_KNOWN: &str = "the tool does not know each step";
pub const MAYBE: &str = "maybe";
pub const TOO_LARGE: &str = "the workflow has too many orders of events to know if";
