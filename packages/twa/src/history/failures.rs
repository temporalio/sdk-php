use super::Reader;
use crate::api::given::APPLICATION_FAILURE;
use crate::api::observed::Observed;
use crate::error::{Error, Result};
use crate::model::Model;
use crate::options::ModelOptions;
use crate::project::Project;
use serde_json::{Value, json};

impl Reader {
    pub(super) fn find_worlds(&mut self, project: &Project, model: &Model, options: &ModelOptions) -> Result<()> {
        for (operation, failure) in &self.failures {
            let Some(name) = self.names.get(operation).or_else(|| self.names.get(&(operation - 1))) else { continue };
            let listed = options.operation(&options.failures, name).map_or(&[][..], Vec::as_slice);
            let mut world = None;
            for limits in model.limits.get(name).into_iter().flatten() {
                world = world.or(model.questions.world_of(failure, listed, limits, &|class, target| project.is_a(class, target))?);
            }
            if let Some(world) = world.as_ref().filter(|world| !self.worlds.contains(world)) {
                self.worlds.push(world.clone());
            }
            let position = self.worlds.iter().position(|known| Some(known) == world.as_ref()).map_or(0, |index| index + 1);
            for event in self.lines.iter_mut().flat_map(|line| &mut line.batch).filter(|event| event["event"] == "reply" && event["id"] == *operation) {
                event["error"][operation.to_string()]["world"] = json!(position);
            }
        }

        Ok(())
    }
}

pub(super) fn failure(id: u64, value: &Value) -> Result<Observed> {
    let mut class = "ApplicationFailure";
    if let Some(fields) = value.as_object() {
        for key in fields.keys().filter(|key| key.ends_with("FailureInfo")) {
            class = match key.as_str() {
                "applicationFailureInfo" => "ApplicationFailure",
                "timeoutFailureInfo" => "TimeoutFailure",
                "canceledFailureInfo" => "CanceledFailure",
                "terminatedFailureInfo" => "TerminatedFailure",
                "serverFailureInfo" => "ServerFailure",
                "activityFailureInfo" => "ActivityFailure",
                "childWorkflowExecutionFailureInfo" => "ChildWorkflowFailure",
                "nexusHandlerFailureInfo" => "HandlerException",
                _ => return Err(Error::Project(format!("The history event {id} has the failure {key}, which is not supported."))),
            };
        }
    }
    let previous = if value["cause"].is_null() { None } else { Some(failure(id, &value["cause"])?) };

    Ok(Observed::new(class, value, previous))
}

pub(super) fn application(message: &str) -> Observed {
    Observed::new(APPLICATION_FAILURE, &json!({ "message": message, "applicationFailureInfo": {} }), None)
}

pub(super) fn wrapped(class: &str, previous: Value) -> Value {
    json!({ "class": class, "message": "", "previous": previous })
}
