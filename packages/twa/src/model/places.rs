use super::Positions;
use crate::compiler::position_key;
use crate::value::parse_value;
use serde_json::Value;

pub(super) fn repeated_operations(cut: &Value, positions: &Positions) -> Option<String> {
    let state = parse_value(cut["trace"].as_array()?.last()?["state"]["state"].as_str()?);
    let operations: Vec<(&str, &str)> = state["operations"]
        .as_array()?
        .iter()
        .map(|operation| (operation["kind"].as_str().unwrap_or_default(), operation["name"].as_str().unwrap_or_default()))
        .collect();

    repeated(&operations, positions)
}

pub(crate) fn repeated(operations: &[(&str, &str)], positions: &Positions) -> Option<String> {
    let count = operations.len();
    let period = (1..=count / 2).find(|&length| operations[count - length..] == operations[count - 2 * length..count - length])?;

    Some(operations[count - period..].iter().map(|(kind, name)| with_place(kind, name, positions)).collect::<Vec<_>>().join(", "))
}

pub(super) fn with_place(kind: &str, name: &str, positions: &Positions) -> String {
    let shown = if name.is_empty() { kind } else { name };
    let command = match kind {
        "activity" => "ExecuteActivity",
        "localActivity" => "ExecuteLocalActivity",
        "child" => "ExecuteChildWorkflow",
        "nexus" => "ExecuteNexusOperation",
        "childSignal" => "SignalExternalWorkflow",
        "timer" => "NewTimer",
        _ => return shown.into(),
    };
    let own: Vec<&String> = positions.get(&position_key(command, name)).into_iter().flatten().filter(|place| !place.starts_with("vendor/")).collect();
    match own[..] {
        [place] => format!("{shown} in {}", place.rsplit('/').next().unwrap_or_default()),
        _ => shown.into(),
    }
}
