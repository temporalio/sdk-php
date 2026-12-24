use crate::ast::Hint;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::types::ACTIVITY_PROXY;

pub fn accept_sdk(project: &Project) -> Result<()> {
    let call = project.method(ACTIVITY_PROXY, "__call")?;
    match call.and_then(|call| call.result.clone()) {
        Some(Hint::Name(name)) if name.eq_ignore_ascii_case("mixed") => Err(Error::Project(
            "The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk.".into(),
        )),
        _ => Ok(()),
    }
}
