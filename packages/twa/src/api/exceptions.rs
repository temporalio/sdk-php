use crate::compiler::CONSTRUCTOR;
use crate::error::Result;
use crate::project::Project;

pub fn has_own_constructor(project: &Project, class: &str) -> Result<bool> {
    Ok(project
        .lineage(class)?
        .iter()
        .any(|class| project.is_own(&class.name) && class.methods.iter().any(|method| method.name.eq_ignore_ascii_case(CONSTRUCTOR))))
}
