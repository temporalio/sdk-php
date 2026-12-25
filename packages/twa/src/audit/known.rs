use super::second::{answers_to_open_checks, improve};
use super::worlds::Worlds;
use crate::checks::finishes;
use crate::error::Result;
use crate::{ModelOptions, Outcome, Project};
use std::path::Path;

pub(super) fn add_known_messages(
    project: &Project,
    class: &str,
    path: &Path,
    options: &ModelOptions,
    seconds: u64,
    left_out: &[String],
    outcomes: &mut [Outcome],
) -> Result<()> {
    let mut worlds = Worlds::one(project, class, ModelOptions { known_messages: true, ..options.clone() })?;
    if worlds.entered[0].left_out.len() == left_out.len() {
        return Ok(());
    }
    let mut found = answers_to_open_checks(&mut worlds, path, seconds, outcomes)?;
    found.retain(|outcome| outcome.check != finishes::NAME);
    improve(outcomes, found);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cases, Verdict};

    #[test]
    fn world_without_unknown_messages_finds_the_error_that_the_cut_world_missed() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php/audit/pairs")).unwrap();
        let path = crate::temp_directory("known-messages").unwrap();
        let options: ModelOptions = serde_json::from_value(serde_json::json!({ "standard": true, "alternatives": "types" })).unwrap();
        let class = "Example\\Pairs\\Dispute";
        let first = Worlds::one(&project, class, options.clone()).unwrap().entered.remove(0);
        let cut = ModelOptions { max_operations: Some(1), ..first.options };
        let mut outcomes = Cases::convert(&project, class, &cut).unwrap().check(&path.join("cut")).unwrap();
        let verdict = |outcomes: &[Outcome]| outcomes.iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap().verdict;
        let before = verdict(&outcomes);

        add_known_messages(&project, class, &path.join("known"), &options, 60, &first.left_out, &mut outcomes).unwrap();

        assert_eq!((before, verdict(&outcomes)), (Verdict::Undetermined, Verdict::Violated));
    }
}
