use super::{Check, Kind};

pub const BEFORE_THE_LAST_MESSAGE: &str = "BeforeTheLastMessage";
pub const COMMAND: &str = "command";
pub const ERROR: &str = "error";
pub const MADE_UP: &str = "NoDataIsMadeUp";
const WAIT: &str = "wait";

const ASSUMED: [(&str, &str); 3] = [(WAIT, "NoWaitIsAssumed"), (ERROR, "NoErrorIsAssumed"), (COMMAND, "NoCommandIsAssumed")];
const NEEDS: [(&str, &str); 7] = [
    ("StandardAwaitsAreYielded", COMMAND),
    ("StandardFinishes", WAIT),
    ("StandardFinishesAfterCancel", WAIT),
    ("FinishesAfterEachMessage", WAIT),
    ("StandardHandlersFinishAtTheEnd", WAIT),
    ("StandardNoOpenOperationAtTheEnd", COMMAND),
    ("StandardNoPhpError", ERROR),
];

pub fn conditions() -> impl Iterator<Item = Check> {
    [BEFORE_THE_LAST_MESSAGE, MADE_UP].into_iter().chain(ASSUMED.map(|(_, name)| name)).map(condition)
}

pub fn condition(name: &str) -> Check {
    Check { name: name.into(), formula: name.into(), kind: Kind::Never, reads: None, watches: None, definition: None }
}

impl Check {
    pub fn needs(&self) -> Vec<(&'static str, Check)> {
        let needs = |kind: &str| self.kind == Kind::Reaches && kind != ERROR || NEEDS.contains(&(&*self.name, kind));

        ASSUMED.iter().filter(|(kind, _)| needs(kind)).map(|(kind, name)| (*kind, condition(name))).collect()
    }
}
