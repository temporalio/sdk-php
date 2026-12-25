use super::{Check, Kind};

const FORMULA: &str = "~(Status \\in {\"completed\", \"continued\"} /\\ \\E i \\in DOMAIN state.awaits : ~Runtime!IsYielded(state, state.awaits[i].promise))";

pub(super) fn check() -> Check {
    Check { name: "StandardAwaitsAreYielded".into(), formula: FORMULA.into(), kind: Kind::Never, reads: None, watches: None, definition: None }
}
