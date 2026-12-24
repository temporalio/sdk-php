use crate::error::{Error, Result};
use crate::tla;
use serde_json::{Value, json};

const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn decode(payloads: &Value, id: u64, kind: &str) -> Result<Vec<Value>> {
    let values = decoded(payloads, id, kind)?;
    in_the_model(&values, id, kind)?;

    Ok(values)
}

pub(crate) fn decoded(payloads: &Value, id: u64, kind: &str) -> Result<Vec<Value>> {
    let mut values = vec![];
    for payload in payloads["payloads"].as_array().into_iter().flatten() {
        let encoding = String::from_utf8(base64(payload["metadata"]["encoding"].as_str().unwrap_or_default())).unwrap_or_default();
        values.push(match encoding.as_str() {
            "binary/null" => Value::Null,
            "json/plain" => serde_json::from_slice(&base64(payload["data"].as_str().unwrap_or_default()))
                .map_err(|error| Error::Project(format!("The history event {id} {kind} has a payload that is not JSON: {error}.")))?,
            other => {
                return Err(Error::Project(format!(
                    "The history event {id} {kind} has a payload with the encoding {other}, and only json/plain and binary/null are supported."
                )));
            }
        });
    }

    Ok(values)
}

fn base64(text: &str) -> Vec<u8> {
    let mut bytes = vec![];
    let mut buffer = 0u32;
    let mut bits = 0;
    for symbol in text.bytes().filter_map(|symbol| BASE64.iter().position(|other| *other == symbol)) {
        buffer = buffer << 6 | symbol as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }

    bytes
}

pub(super) fn in_the_model(values: &[Value], id: u64, kind: &str) -> Result<()> {
    if let Some(number) = values.iter().find_map(tla::outside_the_model) {
        return Err(Error::Project(format!(
            "The history event {id} {kind} contains the number {number}. The model has only integers from -{0} to {0}.",
            tla::LARGEST_INTEGER
        )));
    }

    Ok(())
}

pub(super) fn mark_nulls(value: &mut Value, name: &str) {
    match value {
        Value::Null => *value = json!(name),
        Value::Array(items) => items.iter_mut().for_each(|item| mark_nulls(item, name)),
        Value::Object(fields) => fields.values_mut().for_each(|field| mark_nulls(field, name)),
        _ => {}
    }
}

pub(super) fn php(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().enumerate().map(|(key, item)| json!({ "key": key, "value": php(item) })).collect(),
        Value::Object(fields) => fields.iter().map(|(name, item)| json!({ "key": key(name), "value": php(item) })).collect(),
        other => other.clone(),
    }
}

pub(super) fn key(name: &str) -> Value {
    match name.parse::<i64>() {
        Ok(number) if number.to_string() == name => json!(number),
        _ => json!(name),
    }
}
