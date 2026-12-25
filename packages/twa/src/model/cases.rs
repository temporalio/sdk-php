use super::Model;
use super::chosen::undetermined_with_chosen_results;
use super::names::{module_name, standard_in_use};
use super::outcome::Outcome;
use crate::checks::starts::undetermined_without_failures;
use crate::error::Result;
use crate::options::{ModelOptions, Standard};
use crate::project::Project;
use crate::rules::Rule;
use std::path::Path;
use std::time::Duration;

const STANDARD_CASE: &str = "standard-checks";

pub struct Cases {
    pub(super) world: Model,
    pub(super) cases: Vec<(String, Model)>,
    pub(super) order: Vec<String>,
    without_failures: bool,
}

impl Cases {
    pub fn convert(project: &Project, class: &str, options: &ModelOptions) -> Result<Self> {
        let world = Model::convert(project, class, options)?;
        let effective = ModelOptions { results: world.results.clone(), ..options.clone() };
        let mut cases = vec![];
        for (name, case) in narrowed(&effective)? {
            let model = Model::build(project, class, &case, Some(&world.operations()), &module_name(class), false)?;
            if case.standard == Standard::Switch(true)
                && let Some(error) = standard_in_use(options.rules.keys(), model.checks.iter().map(|check| (&check.name, &check.definition)))
            {
                return Err(error);
            }
            cases.push((name, model));
        }

        Ok(Self { world, cases, order: options.rules.keys().cloned().collect(), without_failures: options.is_without_failures() })
    }

    pub fn check(&self, directory: &Path) -> Result<Vec<Outcome>> {
        self.check_until(directory, self.world.deadline())
    }

    pub(crate) fn check_until(&self, directory: &Path, deadline: Option<Duration>) -> Result<Vec<Outcome>> {
        let mut outcomes = self.world.check_until(directory, deadline)?;
        for (name, model) in &self.cases {
            outcomes.extend(model.check_until(&directory.join(name), deadline)?);
        }
        sort(&mut outcomes, &self.order);
        if self.without_failures {
            undetermined_without_failures(&mut outcomes);
        }
        self.world.found_operations.soften(&mut outcomes);
        self.world.assumed_calls.soften(&mut outcomes);
        undetermined_with_chosen_results(&mut outcomes, &self.world.chosen);

        Ok(outcomes)
    }
}

pub(crate) fn narrowed(options: &ModelOptions) -> Result<Vec<(String, ModelOptions)>> {
    let mut groups: Vec<(ModelOptions, Vec<String>)> = vec![];
    for (name, rule) in &options.rules {
        let Some(given) = &rule.given else {
            continue;
        };
        let case = given.narrow(options, &format!("the rule {name}"))?;
        match groups.iter_mut().find(|(options, _)| *options == case) {
            Some((_, names)) => names.push(name.clone()),
            None => groups.push((case, vec![name.clone()])),
        }
    }
    let mut cases = vec![];
    for (mut case, names) in groups {
        case.rules = names.iter().map(|name| (name.clone(), Rule { given: None, kind: options.rules[name].kind.clone() })).collect();
        cases.push((names[0].clone(), case));
    }
    if let Standard::Case { given } = &options.standard {
        cases.push((STANDARD_CASE.into(), ModelOptions { standard: Standard::Switch(true), ..given.narrow(options, "the standard checks")? }));
    }

    Ok(cases)
}

pub(crate) fn sort(outcomes: &mut [Outcome], order: &[String]) {
    outcomes.sort_by_key(|outcome| order.iter().position(|name| *name == outcome.rule).unwrap_or(usize::MAX));
}
