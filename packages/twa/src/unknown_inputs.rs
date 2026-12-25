use crate::error::Result;
use crate::options::ModelOptions;
use crate::project::Project;
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;

pub const UNKNOWN: &str = "a value that the model does not know";

#[derive(Default, PartialEq, Serialize)]
pub struct UnknownInputs {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    arguments: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    results: Vec<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    signals: IndexMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    updates: IndexMap<String, Vec<String>>,
}

impl UnknownInputs {
    pub fn find(project: &Project, class: &str, world: &ModelOptions, given: &[Value], results: &[String]) -> Result<Self> {
        let workflow = project.workflow(class)?;

        Ok(Self {
            arguments: omitted(project, class, &workflow.handler, given)?,
            results: results.to_vec(),
            signals: omitted_by_message(project, class, &workflow.signals, &world.signals)?,
            updates: omitted_by_message(project, class, &workflow.updates, &world.updates)?,
        })
    }
}

pub fn shown_result(world: &Value, name: &str) -> Option<String> {
    let is_unknown = world["unknown"]["results"].as_array().is_some_and(|names| names.iter().any(|unknown| unknown == name));

    is_unknown.then(|| format!("returns {UNKNOWN}"))
}

pub fn shown_arguments(names: &Value) -> impl Iterator<Item = String> {
    names.as_array().into_iter().flatten().filter_map(Value::as_str).map(|name| format!("${name} = {UNKNOWN}"))
}

fn omitted(project: &Project, class: &str, handler: &str, given: &[Value]) -> Result<Vec<String>> {
    let Some(method) = project.method(class, handler)? else { return Ok(vec![]) };

    Ok(method.parameters.iter().skip(given.len()).filter(|parameter| !parameter.variadic).map(|parameter| parameter.name.clone()).collect())
}

fn omitted_by_message(
    project: &Project,
    class: &str,
    handlers: &[(String, String)],
    messages: &IndexMap<String, Vec<Vec<Value>>>,
) -> Result<IndexMap<String, Vec<String>>> {
    let mut found = IndexMap::new();
    for (name, handler) in handlers {
        let Some(given) = messages.get(name).and_then(|deliveries| deliveries.iter().min_by_key(|given| given.len())) else { continue };
        let names = omitted(project, class, handler, given)?;
        if !names.is_empty() {
            found.insert(name.clone(), names);
        }
    }

    Ok(found)
}
