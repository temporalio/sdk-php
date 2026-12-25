use super::{Check, Kind};

const FORMULA: &str = "Status /= \"stuck\" /\\ (Status = \"running\" /\\ ~Cut(state) /\\ ~CanServe => \\E message \\in Signals \\cup Updates : LET runs == Runtime!Runs(state, <<message>>) IN \\E i \\in DOMAIN runs : runs[i].status /= \"running\" \\/ Runtime!Replies(runs[i]) /= {})";

pub fn check() -> Check {
    Check { name: "StandardNeverStops".into(), formula: FORMULA.into(), kind: Kind::Never, reads: None, watches: None, definition: None }
}
