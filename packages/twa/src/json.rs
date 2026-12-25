use serde_json::{Value, json};
use std::collections::BTreeSet;
use twa_lint::{ClassReport, NotChecked, NotRead, Placed, ProjectReport};

pub fn json(report: &ProjectReport) -> Value {
    json!({
        "classes": report.classes.iter().map(class).collect::<Value>(),
        "findings": report.findings().into_iter().map(finding).collect::<Value>(),
        "not_checked": report.not_checked.iter().map(not_checked).collect::<Value>(),
        "not_read": report.not_read().iter().map(not_read).collect::<Value>(),
    })
}

fn class(own: &ClassReport) -> Value {
    json!({"class": own.class, "mark": own.mark().name()})
}

fn finding((classes, Placed { finding, position }): (BTreeSet<&str>, &Placed)) -> Value {
    let mut value = json!({
        "classes": classes,
        "rule": finding.code,
        "construct": finding.construct,
        "reason": finding.reason,
        "message": finding.message,
        "possible": finding.unknown.is_some(),
        "file": finding.file,
        "line": finding.line,
        "column": position.column,
        "start": position.start,
        "end": position.end,
        "chain": finding.chain,
    });
    if let Some(unknown) = &finding.unknown {
        value["through"] = json!(unknown);
    }

    value
}

fn not_checked(own: &NotChecked) -> Value {
    json!({"class": own.class, "file": own.file, "line": own.line, "message": own.to_string()})
}

fn not_read(own: &NotRead) -> Value {
    let calls = own.calls.iter().map(|(call, at)| json!({"call": call, "places": places(at)}));

    json!({"cause": own.cause, "places": places(&own.places), "calls": calls.collect::<Value>()})
}

fn places(all: &BTreeSet<(String, u32)>) -> Value {
    all.iter().map(|(file, line)| json!({"file": file, "line": line})).collect()
}
