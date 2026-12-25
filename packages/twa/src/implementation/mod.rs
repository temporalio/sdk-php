mod application_failure;
mod walk;

use crate::error::Result;
use crate::project::Project;
use std::collections::BTreeSet;
use walk::Walk;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum FinalFailure {
    #[default]
    Thrown,
    Never,
    Unknown(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thrown {
    pub final_failure: FinalFailure,
    pub types: BTreeSet<String>,
}

pub fn thrown(project: &Project, activity: &str) -> Result<Thrown> {
    let mut implementations = vec![];
    for found in project.implementations(activity)? {
        implementations.push(Walk::of(project, &found.class, &found.method)?);
    }
    let Some(first) = implementations.pop() else {
        return Ok(Thrown { final_failure: FinalFailure::Unknown("the tool finds no implementation in the project".into()), ..Thrown::default() });
    };

    Ok(implementations.into_iter().fold(first, joined))
}

fn joined(one: Thrown, other: Thrown) -> Thrown {
    let final_failure = match (one.final_failure, other.final_failure) {
        (one, other) if one == other => one,
        (FinalFailure::Unknown(reason), _) | (_, FinalFailure::Unknown(reason)) => FinalFailure::Unknown(reason),
        _ => FinalFailure::Unknown("only one of its implementations throws it".into()),
    };

    Thrown { final_failure, types: one.types.intersection(&other.types).cloned().collect() }
}
