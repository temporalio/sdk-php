mod archive;
mod compare;
mod difference;
mod snapshot;
#[cfg(test)]
mod tests;

use crate::api::failures::Questions;
use crate::ast::At;
use crate::error::{ACTIVITY_STUB, Error, Result};
use crate::model::Positions;
use crate::options::Standard;
use crate::sites::Definitions;
use crate::{Arguments, Model, ModelOptions, Project};
use compare::compare;
use indexmap::IndexMap;
use serde_json::Value;
use std::path::Path;

pub(crate) use compare::undetermined;

const VALUES: &str = include_str!("../../runtime/PhpValues.tla");
const RUNTIME: &str = include_str!("../../runtime/WorkflowRuntime.tla");

#[derive(serde::Deserialize)]
struct Earlier {
    options: ModelOptions,
    arguments: Arguments,
    results: IndexMap<String, Vec<Value>>,
    #[serde(default)]
    unknown: Vec<String>,
    #[serde(default)]
    positions: Positions,
    #[serde(default)]
    definitions: Definitions,
    module: String,
    config: String,
    chooses: bool,
    #[serde(skip)]
    late: bool,
}

pub fn compatible(project: &Project, old: &str, new: &str, world: ModelOptions, directory: &Path) -> Result<Value> {
    compare_projects((project, old), (project, new), world, directory)
}

fn earlier_model(project: &Project, class: &str, mut options: ModelOptions) -> Result<Earlier> {
    remove_checks(&mut options);
    options.matcher_keys = true;
    let model = Model::build(project, class, &options, None, "Earlier", false).map_err(|error| Error::Project(format!("Cannot convert {class}. {error}")))?;
    check_foreign_ids(&model).map_err(|error| Error::Project(format!("Cannot convert {class}. {error}")))?;
    Ok(Earlier {
        options,
        arguments: model.arguments,
        results: model.results,
        unknown: model.unknown,
        positions: model.positions,
        definitions: model.definitions,
        module: model.module,
        config: model.config,
        chooses: model.chooses,
        late: model.late,
    })
}

fn later_model(earlier: &Earlier, project: &Project, new: &str) -> Result<Model> {
    let world = ModelOptions { arguments: earlier.arguments.clone(), matcher_keys: true, ..earlier.options.clone() };
    let operations = earlier.results.clone().into_iter().chain(earlier.unknown.iter().map(|name| (name.clone(), vec![]))).collect();
    let later =
        Model::build(project, new, &world, Some(&operations), "Later", true).map_err(|error| Error::Project(format!("Cannot convert {new}. {error}")))?;
    check_foreign_ids(&later).map_err(|error| Error::Project(format!("Cannot convert {new}. {error}")))?;

    Ok(later)
}

fn remove_checks(world: &mut ModelOptions) {
    world.invariants.clear();
    world.properties.clear();
    world.rules.clear();
    world.standard = Standard::Switch(false);
}

fn check_foreign_ids(model: &Model) -> Result<()> {
    model.check_replay()?;
    match model.foreign_ids.first() {
        Some((file, line)) => {
            let at = At { file: file.as_str().into(), line: *line, span: 0..0 };
            Err(Error::refused(&at, "Unsupported activity ID of a stub that a foreign builder makes", &ACTIVITY_STUB))
        }
        None => Ok(()),
    }
}

fn compare_projects(old: (&Project, &str), new: (&Project, &str), world: ModelOptions, directory: &Path) -> Result<Value> {
    let mut earlier = earlier_model(old.0, old.1, world.clone())?;
    let later = later_model(&earlier, new.0, new.1)?;
    if later.questions != Questions::default() {
        earlier = earlier_model(old.0, old.1, ModelOptions { questions: later.questions.clone(), ..world })?;
    }

    compare(earlier, later, directory)
}
