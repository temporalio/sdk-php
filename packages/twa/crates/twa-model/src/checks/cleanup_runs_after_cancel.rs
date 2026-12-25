use super::{Check, Kind};

pub const NAME: &str = "StandardCleanupRunsAfterCancel";

pub(super) fn check<'b>(cleanups: impl Iterator<Item = &'b String>) -> Check {
    let blocks: Vec<_> = cleanups.map(|block| format!("\"{block}\"")).collect();
    let formula = format!(
        "~(Status \\in {{\"failed\", \"cancelled\"}} /\\ state.rejected \\in {{{}}} /\\ state.result.message = Runtime!RejectedRequest)",
        blocks.join(", ")
    );

    Check { name: NAME.into(), formula, kind: Kind::Never, reads: None, watches: Some(("rejected", "\"\"")), definition: None }
}
