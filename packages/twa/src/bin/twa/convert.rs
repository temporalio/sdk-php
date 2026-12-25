use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::{Model, ModelOptions, Project};

pub(super) fn convert(project: &str, workflow: &str, options: &ModelOptions, output: &str) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let project = Project::open(Path::new(project))?;
    let model = Model::convert(&project, &project.resolve(workflow)?, options)?;

    print(format_args!("{}", model.save(Path::new(output))?.display()));
    Ok(ExitCode::SUCCESS)
}
