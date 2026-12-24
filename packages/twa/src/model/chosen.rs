use super::outcome::Outcome;
use crate::breadth::Breadth;
use crate::checks::{can_finish, starts};
use crate::compiler::Compiler;
use crate::error::Result;
use crate::options::{Alternatives, ModelOptions};
use crate::property_values::missing_values;
use crate::rules::Verdict;
use crate::types::{Kind, Types};

pub(super) fn undetermined_with_chosen_results(outcomes: &mut [Outcome], chosen: &[String]) {
    if chosen.is_empty() {
        return;
    }
    for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated) {
        let missing = match outcome.check.strip_prefix(starts::PREFIX) {
            Some(name) => format!("No run starts {name}"),
            None if outcome.check == can_finish::NAME => "No run of the workflow finishes".into(),
            None => continue,
        };
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!(
            "{missing} with the values that the tool chose for the result of {}. Give the option \"results\", or run `twa audit`, which gives more values.",
            chosen.join(" and of ")
        ));
    }
}

pub(super) fn chosen_results(types: &Types, compiler: &Compiler, options: &ModelOptions) -> Result<Vec<String>> {
    let mut chosen = vec![];
    if options.alternatives == Some(Alternatives::Types) {
        return Ok(chosen);
    }
    for (name, kinds) in compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()) {
        for class in kinds.iter().filter(|kind| kind.kind == Kind::Object).filter_map(|kind| kind.class.as_deref()) {
            if !chosen.contains(name) && !missing_values(types, class, Breadth::Small)?.is_empty() {
                chosen.push(name.clone());
            }
        }
    }

    Ok(chosen)
}
