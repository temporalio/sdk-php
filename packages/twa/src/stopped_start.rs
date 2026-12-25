use crate::options::Arguments;
use crate::value::parse_value;
use serde_json::Value;

pub fn stopped_start(cut: &Value, arguments: &Arguments) -> Option<String> {
    let Arguments::Named(tuples) = arguments else { return None };
    if tuples.len() < 2 {
        return None;
    }
    let events = parse_value(cut["trace"][0]["state"]["batch"].as_str()?);
    let start = events.as_array()?.iter().find(|event| event["event"] == "start")?;
    let given = tuples.get(start["arguments"].as_str()?)?.iter().map(Value::to_string).collect::<Vec<_>>();

    Some(format!(" The run begins with start({}).", given.join(", ")))
}
