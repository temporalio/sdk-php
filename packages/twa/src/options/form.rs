use crate::tla;

const LARGEST_COUNT: u64 = tla::LARGEST_INTEGER as u64;
const LARGEST_SECONDS: u64 = 86400;
const LARGEST_MEMORY: u64 = 1048576;
const OPTIONS: &[(&str, Form, &str)] = &[
    ("arguments", Form::Text("be a list of arguments or an object with at least one named list"), r#"{"small": [1]}"#),
    ("results", Form::Text("map each operation name to a list of results"), r#"{"pay": [true, false]}"#),
    (
        "failures",
        Form::Text("map each operation name to a list of failures. Each failure is a message or an object with class, message, type or nonRetryable"),
        r#"{"pay": ["closed"]}"#,
    ),
    ("signals", Form::Text("map each signal name to a list of deliveries. Each delivery is a list of arguments"), r#"{"addName": [["Anna"]]}"#),
    ("updates", Form::Text("map each update name to a list of deliveries. Each delivery is a list of arguments"), r#"{"add": [[1]]}"#),
    ("maxMessages", Form::Integer(0, LARGEST_COUNT, ""), "2"),
    ("cancellable", Form::Text("be true or false"), "true"),
    ("flags", Form::Text("map workflowDeferredHandlerStart or propagateCancellationToNewScopes to true or false"), r#"{"workflowDeferredHandlerStart": true}"#),
    ("batchSize", Form::Integer(1, LARGEST_COUNT, ""), "1"),
    ("lostAttempts", Form::Integer(0, LARGEST_COUNT, ""), "1"),
    ("maxOperations", Form::Integer(0, LARGEST_COUNT, ""), "8"),
    ("invariants", Form::Text("map each name to a TLA+ formula in a string"), r#"{"Safe": "TRUE"}"#),
    ("properties", Form::Text("map each name to a temporal TLA+ formula in a string"), r#"{"Ends": "<> (Status = \"completed\")"}"#),
    ("rules", Form::Text("map each rule name to a rule with one check and an optional given case"), r#"{"Ends": {"eventually": "finished"}}"#),
    ("standard", Form::Text("be true, false or an object with a given case"), r#"{"given": {"cancellable": false}}"#),
    ("engine", Form::Text(r#"be "model" or "run""#), r#""model""#),
    ("seconds", Form::Integer(0, LARGEST_SECONDS, ""), "30"),
    ("memory", Form::Integer(2, LARGEST_MEMORY, " MB"), "1024"),
    ("alternatives", Form::Text(r#"be "types""#), r#""types""#),
    ("matcherKeys", Form::Text("be true or false"), "true"),
];

pub(super) enum Form {
    Text(&'static str),
    Integer(u64, u64, &'static str),
}

impl Form {
    pub(super) fn text(&self) -> String {
        match self {
            Self::Text(text) => (*text).into(),
            Self::Integer(least, largest, unit) => format!("be an integer from {least} to {largest}{unit}"),
        }
    }
}

pub(super) fn allows(key: &str, value: u64) -> bool {
    OPTIONS.iter().any(|(name, form, _)| *name == key && matches!(form, Form::Integer(least, largest, _) if (*least..=*largest).contains(&value)))
}

pub(super) fn invalid(key: &str) -> String {
    if let Some((_, form, example)) = OPTIONS.iter().find(|(name, ..)| *name == key) {
        return format!(r#"The option "{key}" must {}. Example: {{"{key}": {example}}}."#, form.text());
    }
    let nearest = OPTIONS.iter().filter(|(name, ..)| name.len().abs_diff(key.len()) <= 2).map(|(name, _, example)| (distance(key, name), name, example)).min();
    if let Some((0..=2, name, example)) = nearest {
        return format!(r#"The option {key:?} is not known. Use "{name}". Example: {{"{name}": {example}}}."#);
    }
    format!("The option {key:?} is not known. Remove it or use an option from docs/usage.md.")
}

pub(crate) fn distance(key: &str, name: &str) -> usize {
    let mut row: Vec<_> = (0..=name.len()).collect();
    for byte in key.bytes() {
        let mut previous = row[0];
        row[0] += 1;
        for (index, other) in name.bytes().enumerate() {
            let next = (row[index].min(row[index + 1]) + 1).min(previous + usize::from(!byte.eq_ignore_ascii_case(&other)));
            previous = std::mem::replace(&mut row[index + 1], next);
        }
    }
    row[name.len()]
}

pub fn command_line_integer<T: std::str::FromStr + Into<u64> + Copy>(key: &str, value: &str) -> std::result::Result<T, String> {
    match value.parse::<T>() {
        Ok(integer) if allows(key, integer.into()) => Ok(integer),
        _ => {
            let (_, form, example) = OPTIONS.iter().find(|(name, ..)| *name == key).expect("a known option");
            Err(format!("The option --{key} must {}. Example: --{key} {example}.", form.text()))
        }
    }
}
