pub mod details;
pub mod exceptions;
pub mod failures;
pub mod get_input;
pub mod get_update_context;
pub mod getters;
pub mod given;
pub mod info;
pub mod kinds;
pub mod limits;
pub mod mutex;
pub mod observed;
pub mod options;
pub mod promises;
pub mod register_dynamic_query;
pub mod register_dynamic_signal;
pub mod register_dynamic_update;
pub mod register_query;
pub mod register_signal;
pub mod register_update;
pub mod retries;
pub mod scopes;
pub mod stubs;

use indexmap::IndexMap;

const FIELDS: &str = "RunFields";
const INSTANCE: &str = "Runtime == INSTANCE WorkflowRuntime\n";

pub fn with_fields(specification: &str, initial: &str, fields: &IndexMap<&'static str, &'static str>) -> (String, String) {
    if fields.is_empty() {
        return (specification.into(), initial.into());
    }
    let fields: Vec<String> = fields.iter().map(|(field, value)| format!("{field} |-> {value}")).collect();

    (specification.replacen(INSTANCE, &format!("{INSTANCE}{FIELDS} == [{}]\n", fields.join(", ")), 1), format!("({FIELDS} @@ {initial})"))
}

pub fn initial(model: &str, module: &str) -> String {
    let initial = format!("{model}Runtime!Initial");

    if module.contains(&format!("\n{FIELDS} == ")) { format!("({model}{FIELDS} @@ {initial})") } else { initial }
}
