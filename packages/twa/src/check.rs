use crate::cache;
use crate::error::{Error, Result};
use crate::model::{Cases, Outcome};
use crate::options::{ModelOptions, Standard};
use crate::project::Project;
use std::path::Path;

const NO_CHECK: &str = "The options give no check. Give a rule, or remove the option \"standard\": false.";

pub fn check(project: &Project, class: &str, options: &ModelOptions, directory: &Path) -> Result<Vec<Outcome>> {
    let cached = ModelOptions { cache: Some(directory.join(cache::DIRECTORY)), ..with_checks(options)? };
    Cases::convert(project, class, &cached)?.check(directory)
}

pub(crate) fn with_checks(options: &ModelOptions) -> Result<ModelOptions> {
    let gives_no_rule = options.rules.is_empty() && options.invariants.is_empty() && options.properties.is_empty();
    match options.standard {
        Standard::Switch(false) if gives_no_rule && options.standard_omitted => Ok(ModelOptions { standard: Standard::Switch(true), ..options.clone() }),
        Standard::Switch(false) if gives_no_rule => Err(Error::Project(NO_CHECK.into())),
        _ => Ok(options.clone()),
    }
}
