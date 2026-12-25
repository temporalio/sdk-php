use super::{Check, Kind};

const FORMULA: &str = "Status /= \"stuck\" /\\ state.phpError = Null";

pub(super) fn check() -> Check {
    Check { name: "StandardNoPhpError".into(), formula: FORMULA.into(), kind: Kind::Never, reads: None, watches: None, definition: None }
}
