use super::Read;
use super::json::{call, expression_of, json, values_of};
use super::reader::{Frame, Item, Op, Reader, unread};
use serde_json::{Map, Value, json};

impl Reader<'_> {
    pub(super) fn method(&mut self, owner: Item, name: &str, arguments: Vec<Item>, frame: &Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
        let other = |line| Err(unread(line, format!("the method {name}()")));
        match owner {
            Item::World(world) => self.world(*world, name, arguments, frame, ops, line),
            Item::Expression(node) => {
                let joined = |operator: &str| -> Read<Item> {
                    let mut items = vec![node.clone()];
                    for argument in &arguments {
                        let Item::Expression(item) = argument else {
                            return Err(unread(line, format!("the method {name}() with a value that is not an expression")));
                        };
                        items.push(item.clone());
                    }
                    Ok(Item::Expression(json!({operator: items})))
                };
                match (name, arguments.as_slice()) {
                    ("equals" | "lessThan" | "greaterThan", [value]) => {
                        let operator = match name {
                            "equals" => "equals",
                            "lessThan" => "less",
                            _ => "greater",
                        };
                        Ok(Item::Expression(json!({operator: [node, expression_of(value.clone(), line)?]})))
                    }
                    ("oneOf", values) => {
                        let mut items = vec![node.clone()];
                        for value in values {
                            items.push(expression_of(value.clone(), line)?);
                        }
                        Ok(Item::Expression(json!({"oneOf": items})))
                    }
                    ("logicalNot", []) => Ok(Item::Expression(json!({"not": node}))),
                    ("logicalAnd", _) => joined("and"),
                    ("logicalOr", _) => joined("or"),
                    ("implies", [Item::Expression(_)]) => joined("implies"),
                    _ => other(line),
                }
            }
            Item::Activity(activity, filter) => match (name, arguments.as_slice()) {
                ("with", values) => Ok(Item::Activity(activity, Some(values_of(values, line)?))),
                ("started" | "completed" | "failed" | "cancelled" | "executed" | "calls" | "open", []) => {
                    Ok(Item::Expression(json!({name: call(&activity, filter)})))
                }
                ("calledWith", values) => Ok(Item::Expression(json!({"calledWith": {"name": activity, "arguments": values_of(values, line)?}}))),
                _ => other(line),
            },
            Item::Message(message, filter) => match (name, arguments.as_slice()) {
                ("with", values) => Ok(Item::Message(message, Some(values_of(values, line)?))),
                ("received", []) => Ok(Item::Expression(json!({"received": call(&message, filter)}))),
                ("sent", []) => Ok(Item::Expression(json!({"sentSignals": call(&message, filter)}))),
                ("sentToChild" | "sentToWorkflow", [Item::Php(target @ Value::String(_))]) => {
                    let mut signal = json!({"name": message});
                    if let Some(filter) = filter {
                        signal["arguments"] = filter.into();
                    }
                    signal[if name == "sentToChild" { "child" } else { "workflow" }] = target.clone();
                    Ok(Item::Expression(json!({"sentSignals": signal})))
                }
                _ => other(line),
            },
            Item::Update(update, filter) => match (name, arguments.as_slice()) {
                ("with", values) => Ok(Item::Update(update, Some(values_of(values, line)?))),
                ("accepted" | "rejected" | "completed" | "failed", []) => Ok(Item::Expression(json!({format!("{name}Updates"): call(&update, filter)}))),
                ("completedWith", [result]) => {
                    let mut fields = Map::new();
                    fields.insert("name".into(), update.into());
                    if let Some(filter) = filter {
                        fields.insert("arguments".into(), filter.into());
                    }
                    fields.insert("result".into(), json(result.clone(), line)?);
                    Ok(Item::Expression(json!({"updateResults": fields})))
                }
                _ => other(line),
            },
            _ => other(line),
        }
    }
}
