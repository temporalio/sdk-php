use super::{earlier_model, later_model};
use crate::{Model, ModelOptions, Project};
use serde_json::{Value, json};
use std::path::Path;

use crate::api::given::Given;
use crate::model::declared_messages;

fn worlds(project: &Project, class: &str) -> Vec<ModelOptions> {
    let world = |options: Value| serde_json::from_value::<ModelOptions>(options).unwrap();
    let mut worlds = vec![];
    for options in [world(json!({})), world(json!({"alternatives": "types"})), world(json!({"cancellable": true, "maxOperations": 4}))] {
        let options = declared_messages(project, class, &options).map_or(options, |(messages, ..)| messages);
        let Ok(model) = Model::convert(project, class, &options) else { continue };
        let failures = model.operations().keys().map(|name| (name.clone(), vec![Given::default()])).collect();
        worlds.push(ModelOptions { failures, ..options.clone() });
        worlds.push(ModelOptions { results: model.results, ..options.clone() });
        worlds.push(options);
    }

    worlds
}

#[test]
fn each_world_of_a_class_fits_the_same_class() {
    let mut refused = vec![];
    for directory in ["tests/php", "tests/php/audit", "tests/php/audit/world", "tests/php/audit/signals", "tests/php/audit/inputs"] {
        let project = Project::open(Path::new(directory)).unwrap();
        for class in project.workflows().unwrap().into_keys() {
            for world in worlds(&project, &class) {
                let Ok(earlier) = earlier_model(&project, &class, world) else { continue };
                if later_model(&earlier, &project, &class).is_err() && !refused.contains(&class) {
                    refused.push(class.clone());
                }
            }
        }
    }
    let reads_a_side_effect_that_can_have_another_type =
        ["App\\Constructs\\UnknownIncrementWorkflow", "App\\Query\\StampWorkflow", "App\\Run\\UnknownValueWorkflow"];

    assert_eq!(refused, reads_a_side_effect_that_can_have_another_type);
}
