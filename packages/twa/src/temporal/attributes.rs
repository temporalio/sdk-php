use mago_codex::metadata::attribute::AttributeMetadata;

pub const WORKFLOW: &[&str] = &["Temporal\\Workflow\\WorkflowInterface"];
pub const WORKFLOW_METHOD: &[&str] = &["Temporal\\Workflow\\WorkflowMethod"];
pub const SIGNAL_METHOD: &str = "Temporal\\Workflow\\SignalMethod";
pub const UPDATE_METHOD: &str = "Temporal\\Workflow\\UpdateMethod";
pub const ACTIVITY: &[&str] = &[
    "Temporal\\Activity\\ActivityInterface",
    "Temporal\\Activity\\LocalActivityInterface",
];
pub const HANDLERS: &[&str] = &[
    "Temporal\\Workflow\\WorkflowMethod",
    "Temporal\\Workflow\\SignalMethod",
    "Temporal\\Workflow\\QueryMethod",
    "Temporal\\Workflow\\UpdateMethod",
    "Temporal\\Workflow\\UpdateValidatorMethod",
];
pub const STUBS: &[&str] = &[
    "Temporal\\Activity\\ActivityInterface",
    "Temporal\\Activity\\LocalActivityInterface",
    "Temporal\\Workflow\\WorkflowInterface",
];

pub fn has(attributes: &[AttributeMetadata], names: &[&str]) -> bool {
    let is_named = |attribute: &AttributeMetadata| {
        let name = attribute.name.as_bytes();
        names
            .iter()
            .any(|expected| name.eq_ignore_ascii_case(expected.as_bytes()))
    };
    attributes.iter().any(is_named)
}
