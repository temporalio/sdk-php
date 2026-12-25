use super::{AUDIT_BATCH_SIZE, COMBINATIONS, DROPPED};
use crate::api::given::Given;
use crate::breadth::Breadth;
use crate::error::Result;
use crate::model::declared_messages;
use crate::{Model, ModelOptions, Project};
use std::collections::VecDeque;
use std::time::Duration;

pub(super) struct World {
    pub options: ModelOptions,
    pub model: Model,
    pub combined: bool,
    pub uncovered: Vec<String>,
    pub left_out: Vec<String>,
    pub longest: Option<Duration>,
}

pub(crate) struct Worlds<'a> {
    pub project: &'a Project,
    pub class: &'a str,
    weaker: VecDeque<ModelOptions>,
    pub(super) entered: Vec<World>,
    pub needed: usize,
}

impl<'a> Worlds<'a> {
    pub fn of(project: &'a Project, class: &'a str, options: &ModelOptions) -> Result<Self> {
        let two_events = ModelOptions { batch_size: AUDIT_BATCH_SIZE, ..options.clone() };
        let small = ModelOptions { breadth: Breadth::Small, ..options.clone() };

        Ok(Self { weaker: [options.clone(), small].into(), ..Self::one(project, class, two_events)? })
    }

    pub fn one(project: &'a Project, class: &'a str, options: ModelOptions) -> Result<Self> {
        Ok(Self { project, class, weaker: VecDeque::new(), entered: vec![world(project, class, &options)?], needed: 0 })
    }

    pub fn enters(&mut self, index: usize) -> Result<bool> {
        while self.entered.len() <= index {
            let Some(options) = self.weaker.pop_front() else { return Ok(false) };
            let mut world = world(self.project, self.class, &options)?;
            if self.entered.last().is_some_and(|stronger| stronger.model.module == world.model.module) {
                return Ok(false);
            }
            if options.breadth == Breadth::Small {
                world.uncovered.push(DROPPED.into());
            }
            self.entered.push(world);
        }

        Ok(true)
    }

    pub fn drops_values(&self, index: usize) -> bool {
        self.entered[index].options.breadth == Breadth::Small
    }
}

#[cfg(test)]
pub(crate) fn audit_world(project: &Project, class: &str, options: ModelOptions) -> Result<ModelOptions> {
    Ok(Worlds::one(project, class, options)?.entered.remove(0).options)
}

fn world(project: &Project, class: &str, options: &ModelOptions) -> Result<World> {
    let (messages, combined, capped, left_out) = declared_messages(project, class, options)?;
    let model = Model::convert(project, class, &messages)?;
    let options =
        ModelOptions { failures: model.results.keys().chain(&model.unknown).map(|name| (name.clone(), vec![Given::default()])).collect(), ..messages };
    let mut uncovered: Vec<String> = combined.then(|| COMBINATIONS.to_string()).into_iter().chain(left_out.iter().cloned()).collect();
    uncovered.extend(model.fixed_inputs.iter().chain(&model.bounded_loops).cloned());
    for enumeration in model.capped.iter().chain(&capped) {
        let input = format!("each case of {enumeration} between its first and its last case");
        if !uncovered.contains(&input) {
            uncovered.push(input);
        }
    }

    Ok(World { options, model, combined, uncovered, left_out, longest: None })
}
