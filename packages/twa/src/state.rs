use crate::rules::{self, Call, Expression, Returned, Test, is_any};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::cmp::Ordering;

pub(crate) const SENT_SIGNAL: &str = "childSignal";
pub(crate) const FINISHED: [&str; 4] = ["completed", "failed", "cancelled", "continued"];

#[derive(Clone, Default)]
pub struct Operation {
    pub kind: String,
    pub name: String,
    pub args: Value,
    pub status: String,
    pub cancelled: bool,
    pub abandoned: bool,
    pub executed: usize,
    pub target: Value,
}

#[derive(Clone)]
pub struct State {
    pub status: String,
    pub operations: IndexMap<u64, Operation>,
    pub result: Value,
    pub workflow: Value,
    pub handlers: bool,
    pub php_error: Value,
    pub cancel_requested: bool,
    pub received: Vec<(String, Value)>,
    pub updates: IndexMap<String, Update>,
    pub queries: IndexMap<String, Value>,
}

#[derive(Clone)]
pub struct Update {
    pub name: String,
    pub args: Value,
    pub status: String,
    pub result: Value,
}

impl State {
    fn has_started_child(&self, child: u64) -> bool {
        self.operations.values().any(|start| start.kind == "childStart" && start.status == "completed" && start.args == json!([child]))
    }

    pub(crate) fn is_left_open(&self, id: u64) -> bool {
        let operation = &self.operations[&id];

        operation.status == "open" && operation.kind != "timer" && !(operation.abandoned && self.has_started_child(id))
    }
}

pub(crate) fn truth(test: &Expression, state: &State) -> bool {
    value(test, state).as_bool().unwrap_or(false)
}

pub(crate) fn values(test: &Test, state: &State, received: Option<&Value>) -> Vec<String> {
    let mut lines = vec![];
    for atom in test.atoms() {
        let shown = match atom {
            Expression::Status(_) => json!(state.status),
            Expression::PhpError if !state.php_error.is_null() => state.php_error.clone(),
            Expression::Received(call) if let Some(received) = received => received[rules::label(call)]["count"].clone(),
            _ => value(atom, state),
        };
        let text = match shown {
            _ if missing(atom, state) || opaque(&shown) => "unknown".into(),
            Value::String(text) if matches!(atom, Expression::Status(_) | Expression::PhpError) => text,
            other => other.to_string(),
        };
        lines.push(format!("{} = {text}", rules::describe(atom)));
    }

    lines
}

fn opaque(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.get("constant").is_some_and(|constant| constant == "Opaque") || fields.values().any(opaque),
        Value::Array(items) => items.iter().any(opaque),
        _ => false,
    }
}

fn compare_numbers(left: &Value, right: &Value) -> Option<Ordering> {
    match (left.as_number()?.as_i128(), right.as_number()?.as_i128()) {
        (Some(a), Some(b)) => Some(a.cmp(&b)),
        _ => left.as_f64()?.partial_cmp(&right.as_f64()?),
    }
}

pub(crate) fn equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(_), Value::Number(_)) => compare_numbers(left, right) == Some(Ordering::Equal),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().zip(b).all(|((k, x), (l, y))| k == l && equal(x, y)),
        _ => left == right,
    }
}

fn value(test: &Expression, state: &State) -> Value {
    if let Expression::Equals(left, right) | Expression::Less(left, right) | Expression::Greater(left, right) = test
        && [left, right].into_iter().any(|side| missing(side, state))
    {
        return Value::Bool(false);
    }
    let any = |call: &Call, test: fn(&Operation) -> bool| Value::Bool(named(state, call).any(test));
    let updates = |call: &Call, statuses: &[&str], result: Option<&Value>| {
        let counted = state.updates.values().filter(|update| {
            update.name == call.name
                && fits(&update.args, call.arguments.as_ref())
                && statuses.contains(&update.status.as_str())
                && result.is_none_or(|result| fits(&json!([update.result]), Some(&vec![result.clone()])))
        });
        json!(counted.count())
    };
    match test {
        Expression::Status(status) => Value::Bool(state.status == *status),
        Expression::Finished => Value::Bool(FINISHED.contains(&state.status.as_str())),
        Expression::Started(call) => any(call, |_| true),
        Expression::Completed(call) => any(call, |operation| operation.status == "completed"),
        Expression::Failed(call) => any(call, |operation| operation.status == "failed"),
        Expression::Cancelled(call) => any(call, |operation| operation.cancelled),
        Expression::Open(call) => any(call, |operation| operation.status == "open"),
        Expression::Executed(call) => json!(named(state, call).map(|operation| operation.executed).sum::<usize>()),
        Expression::Calls(call) => json!(named(state, call).count()),
        Expression::SentSignals(sent) => {
            let signal = sent.signal();
            let targets = |operation: &Operation| {
                signal.child.as_ref().is_none_or(|child| operation.target["child"] == *child)
                    && signal.workflow.as_ref().is_none_or(|workflow| operation.target["workflow"] == *workflow)
            };
            let sent = state.operations.values().filter(|operation| {
                operation.kind == SENT_SIGNAL && operation.name == signal.name && fits(&operation.args, signal.arguments.as_ref()) && targets(operation)
            });
            json!(sent.count())
        }
        Expression::CalledWith { name, arguments } => any(&Call { name: name.clone(), arguments: Some(arguments.clone()) }, |_| true),
        Expression::Received(call) => {
            json!(state.received.iter().filter(|(name, args)| *name == call.name && fits(args, call.arguments.as_ref())).count())
        }
        Expression::AcceptedUpdates(call) => updates(call, &["accepted", "completed", "failed"], None),
        Expression::RejectedUpdates(call) => updates(call, &["rejected"], None),
        Expression::CompletedUpdates(call) => updates(call, &["completed"], None),
        Expression::FailedUpdates(call) => updates(call, &["failed"], None),
        Expression::UpdateResults(Returned { name, arguments, result }) => {
            updates(&Call { name: name.clone(), arguments: arguments.clone() }, &["completed"], Some(result))
        }
        Expression::Result(path) => part(&state.result, path).unwrap_or_default(),
        Expression::Property(path) => part(&state.workflow, path).unwrap_or_default(),
        Expression::Continuation(path) => part(&state.result, path).unwrap_or_default(),
        Expression::Query(call) => state.queries.get(&rules::label(call)).cloned().unwrap_or_default(),
        Expression::Value(value) => value.clone(),
        Expression::Equals(left, right) => Value::Bool(equal(&value(left, state), &value(right, state))),
        Expression::Less(left, right) => Value::Bool(compare_numbers(&value(left, state), &value(right, state)) == Some(Ordering::Less)),
        Expression::Greater(left, right) => Value::Bool(compare_numbers(&value(left, state), &value(right, state)) == Some(Ordering::Greater)),
        Expression::Not(test) => Value::Bool(!truth(test, state)),
        Expression::And(items) => Value::Bool(items.iter().all(|item| truth(item, state))),
        Expression::Or(items) => Value::Bool(items.iter().any(|item| truth(item, state))),
        Expression::Implies(left, right) => Value::Bool(!truth(left, state) || truth(right, state)),
        Expression::OneOf(items) => value(&rules::one_of(items), state),
        Expression::OpenOperation => Value::Bool(state.operations.keys().any(|id| state.is_left_open(*id))),
        Expression::HandlerRunning => Value::Bool(!state.handlers),
        Expression::PhpError => Value::Bool(!state.php_error.is_null()),
        Expression::CancelRequested => Value::Bool(state.cancel_requested),
    }
}

fn fits(values: &Value, arguments: Option<&Vec<Value>>) -> bool {
    let fit = |pattern: &Vec<Value>, values: &Vec<Value>| {
        values.len() == pattern.len() && values.iter().zip(pattern).all(|(value, item)| is_any(item) || equal(value, item))
    };

    arguments.is_none_or(|pattern| values.as_array().is_some_and(|values| fit(pattern, values)))
}

fn named<'a>(state: &'a State, call: &'a Call) -> impl Iterator<Item = &'a Operation> {
    state
        .operations
        .values()
        .filter(move |operation| operation.kind != SENT_SIGNAL && operation.name == call.name && fits(&operation.args, call.arguments.as_ref()))
}

fn missing(test: &Expression, state: &State) -> bool {
    match test {
        Expression::Result(path) => state.status != "completed" || part(&state.result, path).is_none(),
        Expression::Property(path) => part(&state.workflow, path).is_none(),
        Expression::Continuation(path) => state.status != "continued" || part(&state.result, path).is_none(),
        Expression::Query(call) => !state.queries.contains_key(&rules::label(call)),
        _ => false,
    }
}

fn part(value: &Value, path: &[String]) -> Option<Value> {
    let mut current = value;
    for key in path {
        current = match current {
            Value::Object(fields) => fields.get(key)?,
            Value::Array(items) => {
                let index = key.parse::<usize>().ok()?;
                if index.to_string() != *key {
                    return None;
                }
                items.get(index)?
            }
            _ => return None,
        };
    }

    Some(current.clone())
}
