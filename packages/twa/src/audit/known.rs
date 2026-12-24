use super::audit_world;
use super::second::{SecondWorld, improve};
use crate::checks::finishes;
use crate::error::Result;
use crate::{ModelOptions, Outcome};

pub(super) fn add_known_messages(second: &SecondWorld, options: &ModelOptions, left_out: &[String], outcomes: &mut [Outcome]) -> Result<()> {
    let (world, .., without) = audit_world(second.project, second.class, &ModelOptions { known_messages: true, ..options.clone() })?;
    if without.len() == left_out.len() {
        return Ok(());
    }
    let mut found = second.check(&world)?;
    found.retain(|outcome| outcome.check != finishes::NAME);
    improve(outcomes, found);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cases, Project, Verdict};
    use std::path::Path;

    #[test]
    fn world_without_unknown_messages_finds_the_error_that_the_cut_world_missed() {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php/audit/pairs")).unwrap();
        let path = crate::temp_directory("known-messages").unwrap();
        let options: ModelOptions = serde_json::from_value(serde_json::json!({ "standard": true, "alternatives": "types" })).unwrap();
        let class = "Example\\Pairs\\Dispute";
        let (world, .., left_out) = audit_world(&project, class, &options).unwrap();
        let cut = ModelOptions { max_operations: Some(1), ..world };
        let mut outcomes = Cases::convert(&project, class, &cut).unwrap().check(&path.join("cut")).unwrap();
        let verdict = |outcomes: &[Outcome]| outcomes.iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap().verdict;
        let before = verdict(&outcomes);
        let second = SecondWorld { project: &project, class, path: path.join("known"), is_cut: false, seconds: 60 };

        add_known_messages(&second, &options, &left_out, &mut outcomes).unwrap();

        assert_eq!((before, verdict(&outcomes)), (Verdict::Undetermined, Verdict::Violated));
    }
}
