use super::json::values_of;
use super::reader::{Frame, Item, Op, Reader, Unread, World, unread};
use super::{Assertion, Read};
use crate::api::given::Given;
use crate::checks;
use crate::deliveries::handlers;
use serde_json::{Map, Value, json};

impl Reader<'_> {
    pub(super) fn world(&mut self, mut world: World, name: &str, arguments: Vec<Item>, frame: &Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
        let text = |item: &Item| match item {
            Item::Php(Value::String(text)) => Ok(text.clone()),
            _ => Err(unread(line, format!("the method {name}() with a value that is not a string"))),
        };
        let expression = |item: &Item| match item {
            Item::Expression(node) => Ok(node.clone()),
            _ => Err(unread(line, format!("the method {name}() with a value that is not an expression"))),
        };
        let number = |item: &Item| match item {
            Item::Php(count) if count.is_u64() => Ok(count.clone()),
            _ => Err(Unread { line, message: format!("calls {name}() with an invalid count. Use an integer of 0 or more") }),
        };
        let key = |prefix: &str| name[prefix.len()..].to_ascii_lowercase();
        match (name, arguments.as_slice()) {
            ("withNoResult", [operation]) => set(&mut world.options, &["results", &text(operation)?], json!([])),
            ("withCancellation", []) => set(&mut world.options, &["cancellable"], json!(true)),
            ("withLostAttempts", [count]) => set(&mut world.options, &["lostAttempts"], number(count)?),
            ("withMaxMessages", [count]) => set(&mut world.options, &["maxMessages"], number(count)?),
            ("withBatchSize", [count]) => set(&mut world.options, &["batchSize"], number(count)?),
            ("withMaxOperations", [count]) => set(&mut world.options, &["maxOperations"], number(count)?),
            ("withoutCancellation", []) => set(&mut world.given, &["cancellable"], json!(false)),
            ("withoutLostAttempts", []) => set(&mut world.given, &["lostAttempts"], json!(0)),
            ("atMostMessages", [count]) => set(&mut world.given, &["maxMessages"], number(count)?),
            ("atMostBatchSize", [count]) => set(&mut world.given, &["batchSize"], number(count)?),
            ("atMostLostAttempts", [count]) => set(&mut world.given, &["lostAttempts"], number(count)?),
            ("atMostOperations", [count]) => set(&mut world.given, &["maxOperations"], number(count)?),
            ("onlyArguments", names) => set(&mut world.given, &["arguments"], json!(names.iter().map(text).collect::<Read<Vec<_>>>()?)),
            (
                "withArguments" | "withResults" | "withFailures" | "withSignals" | "withUpdates" | "onlyResults" | "onlyFailures" | "onlySignals"
                | "onlyUpdates",
                [operation, rest @ ..],
            ) => {
                let operation = text(operation)?;
                let mut values = values_of(rest, line)?;
                let (target, prefix) = if name.starts_with("with") { (&mut world.options, "with") } else { (&mut world.given, "only") };
                let kind = key(prefix);
                if kind == "failures" && values.iter().any(|value| !Given::is_valid(value)) {
                    return Err(Unread {
                        line,
                        message: format!(
                            "calls {name}() with an invalid failure. Use a message or an array with the keys class, message, type or nonRetryable for each failure"
                        ),
                    });
                }
                if matches!(kind.as_str(), "signals" | "updates") {
                    if values.is_empty() && prefix == "with" {
                        values.push(json!([]));
                    }
                    let handlers = handlers(self.project, &world.class, kind.trim_end_matches('s'), &operation);
                    let handler = handlers.iter().min_by_key(|handler| handler.needed);
                    for value in &values {
                        let Some(args) = value.as_array() else {
                            let argument = match value {
                                Value::String(text) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
                                Value::Object(_) => "...".into(),
                                _ => value.to_string(),
                            };
                            return Err(Unread {
                                line,
                                message: format!(
                                    "calls {name}() with an invalid delivery. Each delivery is a list of arguments. Use {name}('{operation}', [{argument}])"
                                ),
                            });
                        };
                        if let Some(handler) = handler {
                            let count = handler.needed;
                            if args.len() < count {
                                let unit = if count == 1 { "argument" } else { "arguments" };
                                return Err(Unread {
                                    line,
                                    message: format!("calls {name}() with too few arguments for {} needs {count} {unit}", handler.name),
                                });
                            }
                        }
                    }
                }
                set(target, &[&kind, &operation], values.into());
            }
            ("withoutResults" | "withoutFailures" | "withoutSignals" | "withoutUpdates", names) => {
                let kind = key("without");
                let names = match names {
                    [] => world.options.get(&kind).and_then(Value::as_object).map_or(vec![], |items| items.keys().cloned().collect()),
                    names => names.iter().map(text).collect::<Read<Vec<_>>>()?,
                };
                for operation in names {
                    set(&mut world.given, &[&kind, &operation], json!([]));
                }
            }
            ("assertAlways" | "assertNever" | "assertEventually" | "assertReachable", [test]) => {
                self.rule(&world, json!({key("assert"): expression(test)?}), frame, ops, line);
            }
            ("assertWhen", [condition, then]) => {
                self.rule(&world, json!({"when": {"condition": expression(condition)?, "then": expression(then)?}}), frame, ops, line)
            }
            ("assertLeadsTo", [from, to]) => self.rule(&world, json!({"leadsTo": {"from": expression(from)?, "to": expression(to)?}}), frame, ops, line),
            ("assertStep", [from, to]) => self.rule(&world, json!({"step": {"from": expression(from)?, "to": expression(to)?}}), frame, ops, line),
            ("assertNoStep", [from, to]) => self.rule(&world, json!({"step": {"from": expression(from)?, "to": {"not": expression(to)?}}}), frame, ops, line),
            ("assertPrecedes", [first, then]) => {
                self.rule(&world, json!({"never": {"and": [expression(then)?, {"not": expression(first)?}]}}), frame, ops, line);
            }
            ("assertCompensated", [action, compensation]) => {
                let condition = json!({"and": ["finished", {"not": {"status": "completed"}}, {"completed": text(action)?}]});
                self.rule(&world, json!({"when": {"condition": condition, "then": {"completed": text(compensation)?}}}), frame, ops, line);
            }
            (_, []) if let Some(checks) = checks::asserted(name) => {
                let standard = if world.given.is_empty() { json!(true) } else { json!({"given": world.given}) };
                let mut options = world.options.clone();
                options.insert("standard".into(), standard);
                self.assert(&world, options, checks, ops, line);
            }
            _ => return Err(unread(line, format!("the method {name}()"))),
        }
        if name.starts_with("assert") {
            return Ok(Item::Php(Value::Null));
        }

        Ok(Item::World(Box::new(world)))
    }

    pub(super) fn rule(&mut self, world: &World, kind: Value, frame: &Frame, ops: &mut Vec<Op>, line: u32) {
        let mut rule = Map::new();
        if !world.given.is_empty() {
            rule.insert("given".into(), world.given.clone().into());
        }
        rule.extend(kind.as_object().cloned().unwrap_or_default());
        let mut options = world.options.clone();
        options.insert("rules".into(), json!({frame.method.clone(): rule}));
        self.assert(world, options, "", ops, line);
    }

    fn assert(&mut self, world: &World, options: Map<String, Value>, checks: &'static str, ops: &mut Vec<Op>, line: u32) {
        ops.push(Op::Assert(self.assertions.len()));
        self.assertions.push(Assertion { class: world.class.clone(), options: options.into(), line, checks });
    }
}

fn set(target: &mut Map<String, Value>, path: &[&str], value: Value) {
    let (last, parents) = path.split_last().unwrap_or((&"", &[]));
    let mut target = target;
    for key in parents {
        let entry = target.entry(key.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        target = entry.as_object_mut().unwrap_or_else(|| unreachable!());
    }
    target.insert(last.to_string(), value);
}
