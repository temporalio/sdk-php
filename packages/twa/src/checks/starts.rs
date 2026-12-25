use super::{Audited, Facts, StandardCheck};
use crate::audit::Deepening;
use crate::error::Result;
use crate::operation_names::SOME_OPERATION;
use crate::rules::{Call, Check, Expression, Failure, Test, exists, listed};
use crate::{ModelOptions, Outcome, Verdict, tla};
use serde_json::Value;

pub const PREFIX: &str = "StandardStarts_";
const DEFINITION: &str = "StandardStarts";
const MINIMUM_VERSIONS: &str = "MinimumVersions";

pub const CHECK: StandardCheck = StandardCheck { name: PREFIX, assertion: Some("assertEachOperationStarts"), checks, read, ..StandardCheck::PLAIN };

fn checks(facts: &Facts) -> Vec<Check> {
    let check = |(number, operation): (usize, &&str)| {
        let formula = format!("~{}", exists(&format!("state.operations[id].name = {}", tla::string(operation))));
        let test = Test::Exists { test: Expression::Started(Call::from(*operation)), uncut: false };
        let failure = Failure::Starts((*operation).into());

        Check { definition: format!("{DEFINITION}{number}"), ..Check::standard(&format!("{PREFIX}{operation}"), formula, false, false, failure, test) }
    };

    (1..).zip(facts.operations.iter().filter(|name| **name != SOME_OPERATION)).map(check).collect()
}

pub fn is_definition(name: &str) -> bool {
    name.strip_prefix(DEFINITION).is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn read(audited: &mut Audited, outcome: &mut Outcome) -> Result<()> {
    if outcome.verdict != Verdict::Violated {
        return Ok(());
    }
    if audited.is_versioned {
        let name = outcome.check.clone();
        let Audited { worlds, first, path, seconds, .. } = audited;
        let found = Deepening { worlds, first: *first, path: &path.join(MINIMUM_VERSIONS), is_cut: false, seconds: *seconds }
            .outcomes(|world| ModelOptions { minimum_versions: Some(name.clone()), ..world.clone() })?;
        if let Some(found) = found.into_iter().find(|found| found.verdict == Verdict::Holds) {
            *outcome = found;
            return Ok(());
        }
    }
    if !audited.uncovered.is_empty() {
        let name = &outcome.check[PREFIX.len()..];
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!("No run starts {name} in the world of the audit. The world does not hold {}.", listed(audited.uncovered)));
    }

    Ok(())
}

pub fn undetermined_without_failures(outcomes: &mut [Outcome]) {
    let starts = || outcomes.iter().filter(|outcome| outcome.check.starts_with(PREFIX));
    let mut started: Vec<&Outcome> = starts().filter(|outcome| outcome.verdict == Verdict::Holds).collect();
    if started.is_empty() {
        started = starts().collect();
    }
    let failures = started.iter().map(|outcome| format!("{}: [\"failed\"]", Value::from(&outcome.check[PREFIX.len()..]))).collect::<Vec<_>>().join(", ");
    for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated && outcome.check.starts_with(PREFIX)) {
        let name = &outcome.check[PREFIX.len()..];
        outcome.message = Some(format!(
            "No run starts {name} in a world without failures. Give the option \"failures\", for example {{\"failures\": {{{failures}}}}}, or run `twa audit`, which gives a failure to each operation."
        ));
        outcome.verdict = Verdict::Undetermined;
    }
}
