use super::Positions;
use super::sample::observed;
use crate::compiler::{PHP_ERROR, position_key};
use crate::host::{Operation, State, Update};
use crate::report::plain;
use crate::tla;
use serde_json::{Value, json};

pub(super) fn host_state(state: &Value, shown: &[String], positions: &Positions) -> State {
    let plain_items = |items: &Value| Value::Array(items.as_array().into_iter().flatten().map(plain).collect());
    let numbered_operations = numbered(&state["operations"]);
    let operations = numbered_operations
        .iter()
        .map(|&(id, operation)| {
            let number = |field: &str| operation[field].as_u64().unwrap_or_default();
            let text = |field: &str| operation[field].as_str().unwrap_or_default().to_string();
            let operation = Operation {
                kind: text("kind"),
                name: text("name"),
                args: plain_items(&operation["args"]),
                wait: operation["wait"] == true,
                abandoned: operation["abandoned"] == true,
                cancellation: text("cancellation"),
                status: text("status"),
                cancelled: operation["cancelled"] == true,
                executed: number("executed") as usize,
                attempts: number("attempts"),
                target: operation["child"]
                    .as_u64()
                    .and_then(|child| numbered_operations.iter().find(|(other, _)| *other == child))
                    .map_or(Value::Null, |(_, child)| json!({ "child": child["name"] })),
                ..Operation::default()
            };
            (id, operation)
        })
        .collect();
    let updates = state["updates"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, update)| {
            let (name, args) = update["message"].as_object()?.iter().next()?;
            let status = update["status"].as_str().unwrap_or_default().to_string();
            Some((id.clone(), Update { name: name.clone(), args: plain_items(args), status, result: plain(&update["result"]) }))
        })
        .collect();
    let heap = &state["heap"][0];
    let workflow = shown.iter().filter_map(|field| heap.get(tla::identifier(field)).map(|value| (field.clone(), plain(value)))).collect();
    let promises = state["promises"].as_array().map_or(&[][..], Vec::as_slice);
    let pending = |scope: &Value| {
        let promise = scope["promise"].as_u64().and_then(|index| promises.get((index as usize).checked_sub(1)?));
        matches!(scope["kind"].as_str(), Some("signal" | "update")) && promise.is_some_and(|promise| promise["status"] == "pending")
    };

    State {
        status: state["status"].as_str().unwrap_or_default().to_string(),
        operations,
        result: if state["status"] == "continued" { plain_items(&state["result"]) } else { plain(&state["result"]) },
        workflow: Value::Object(workflow),
        handlers: !state["scopes"].as_array().into_iter().flatten().any(pending),
        php_error: php_error(&state["phpError"], positions),
        messages: 0,
        cancel_requested: false,
        lost: 0,
        received: vec![],
        updates,
        queries: state["queries"].as_object().into_iter().flatten().filter_map(|(label, found)| Some((label.clone(), plain(found.get(0)?)))).collect(),
        due: vec![],
    }
}

fn php_error(error: &Value, positions: &Positions) -> Value {
    let Some(class) = error["class"].as_str() else {
        return Value::Null;
    };
    let text = format!("{class}: {}", observed(error["message"].clone()).as_str().unwrap_or_default());

    Value::String(match positions.get(&position_key(PHP_ERROR, &text)).or_else(|| positions.get(&position_key(PHP_ERROR, class))) {
        Some(sites) => format!("{text} at {}", sites.join(" or ")),
        None => text,
    })
}

fn numbered(items: &Value) -> Vec<(u64, &Value)> {
    match items {
        Value::Array(items) => (1..).zip(items).collect(),
        Value::Object(items) => items.iter().filter_map(|(id, item)| Some((id.parse().ok()?, item))).collect(),
        _ => vec![],
    }
}
