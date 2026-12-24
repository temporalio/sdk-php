use super::counted::label;
use super::exists;
use super::names::Names;
use super::rule::{Call, Expression, Returned};
use super::unknown::unknown;
use crate::compiler::OPERATION_ORIGIN;
use crate::error::{Error, Result};
use crate::tla;
use serde_json::Value;

const STATUSES: [&str; 7] = ["new", "running", "completed", "failed", "cancelled", "continued", "stuck"];
pub const FINISHED: &str = "Status \\in {\"completed\", \"failed\", \"cancelled\", \"continued\"}";
pub const OPEN: &str = "state.operations[id].status = \"open\"";
pub const LEFT_OPEN: &str = "state.operations[id].status = \"open\" /\\ state.operations[id].kind /= \"timer\" /\\ ~Runtime!IsDetached(state, id)";
const SENT_SIGNAL: &str = "state.operations[id].kind = \"childSignal\"";

impl Names<'_> {
    pub(super) fn expression(&self, expression: &Expression, rule: &str) -> Result<String> {
        let compare = |left: &Expression, operator: &str, right: &Expression| -> Result<String> {
            let left_value = self.expression(left, rule)?;
            let right_value = self.expression(right, rule)?;
            let comparison = if operator == "=" {
                format!("Same({left_value}, {right_value})")
            } else {
                format!("(IsNumber({left_value}) /\\ IsNumber({right_value}) /\\ {left_value} {operator} {right_value})")
            };
            let side_unknown = |side: &Expression| unknown(rule, &serde_json::json!(side).to_string(), self.value_origin(side));
            let (left_unknown, right_unknown) = (side_unknown(left), side_unknown(right));
            let comparison = format!("(Known({left_value}, {left_unknown}) /\\ Known({right_value}, {right_unknown}) /\\ {comparison})");
            let guards = [left, right]
                .into_iter()
                .filter_map(|side| self.located(side, rule).transpose())
                .map(|set| set.map(|set| format!("{set} /= {{}}")))
                .collect::<Result<Vec<_>>>()?;
            Ok(if guards.is_empty() { comparison } else { format!("({} /\\ {comparison})", guards.join(" /\\ ")) })
        };
        let list = |items: &[Expression], operator: &str, empty: &str| -> Result<String> {
            let items = items.iter().map(|item| self.expression(item, rule)).collect::<Result<Vec<_>>>()?;
            Ok(if items.is_empty() { empty.into() } else { format!("({})", items.join(&format!(" {operator} "))) })
        };

        match expression {
            Expression::Status(status) if STATUSES.contains(&status.as_str()) => Ok(format!("Status = {}", tla::string(status))),
            Expression::Status(status) => Err(Error::Project(format!("The status {status} does not exist."))),
            Expression::Finished => Ok(format!("({FINISHED})")),
            Expression::Started(call) => self.operation(call, rule, None),
            Expression::Completed(call) => self.operation(call, rule, Some("state.operations[id].status = \"completed\"")),
            Expression::Failed(call) => self.operation(call, rule, Some("state.operations[id].status = \"failed\"")),
            Expression::Cancelled(call) => self.operation(call, rule, Some("state.operations[id].cancelled")),
            Expression::Executed(call) => Ok(format!("Attempts({{id \\in DOMAIN state.operations : {}}})", self.call(call, rule)?)),
            Expression::Calls(call) => Ok(format!("Cardinality({{id \\in DOMAIN state.operations : {}}})", self.call(call, rule)?)),
            Expression::SentSignals(sent) => {
                let signal = sent.signal();
                let mut tests = vec![SENT_SIGNAL.to_string(), format!("state.operations[id].name = {}", tla::string(&signal.name))];
                if let Some(child) = &signal.child {
                    tests.push(format!(
                        "\"child\" \\in DOMAIN state.operations[id] /\\ state.operations[state.operations[id].child].name = {}",
                        tla::string(child)
                    ));
                }
                if let Some(workflow) = &signal.workflow {
                    let part = format!("the ID of the external workflow of {}", signal.name);
                    let id = pattern(&[Value::String(workflow.clone())]);
                    tests.push(format!(
                        "\"workflow\" \\in DOMAIN state.operations[id] /\\ Fitting(<<state.operations[id].workflow>>, {id}, {})",
                        unknown(rule, &part, &[])
                    ));
                }
                Ok(format!(
                    "Cardinality({{id \\in DOMAIN state.operations : {}{}}})",
                    tests.join(" /\\ "),
                    fitting(signal.arguments.as_ref(), rule, &signal.name, &[])
                ))
            }
            Expression::CalledWith { name, arguments } => self.operation(&Call { name: name.clone(), arguments: Some(arguments.clone()) }, rule, None),
            Expression::Open(call) => self.operation(call, rule, Some(OPEN)),
            Expression::Received(call) if self.messages.contains(&call.name.as_str()) => {
                let label = label(call);
                self.received.borrow_mut().push((label.clone(), message_pattern(call)));
                Ok(format!("state.received[{}].count", tla::string(&label)))
            }
            Expression::Received(call) => Err(Error::missing(&format!("the rule {rule}"), "signal or update", &call.name, self.messages.clone())),
            Expression::AcceptedUpdates(call) => self.updates(call, rule, "{\"accepted\", \"completed\", \"failed\"}", None),
            Expression::RejectedUpdates(call) => self.updates(call, rule, "{\"rejected\"}", None),
            Expression::CompletedUpdates(call) => self.updates(call, rule, "{\"completed\"}", None),
            Expression::FailedUpdates(call) => self.updates(call, rule, "{\"failed\"}", None),
            Expression::UpdateResults(Returned { name, arguments, result }) => {
                self.updates(&Call { name: name.clone(), arguments: arguments.clone() }, rule, "{\"completed\"}", Some(result))
            }
            Expression::Result(_) | Expression::Property(_) | Expression::Continuation(_) | Expression::Query(_) => {
                Ok(format!("Only({})", self.located(expression, rule)?.unwrap_or_default()))
            }
            Expression::Value(value) => Ok(tla::literal(value)),
            Expression::Equals(left, right) => compare(left, "=", right),
            Expression::Less(left, right) => compare(left, "<", right),
            Expression::Greater(left, right) => compare(left, ">", right),
            Expression::Not(test) => Ok(format!("~({})", self.expression(test, rule)?)),
            Expression::And(items) => list(items, "/\\", "TRUE"),
            Expression::Or(items) => list(items, "\\/", "FALSE"),
            Expression::Implies(left, right) => Ok(format!("({} => {})", self.expression(left, rule)?, self.expression(right, rule)?)),
            Expression::OneOf(items) if !items.is_empty() => self.expression(&one_of(items), rule),
            Expression::OneOf(_) => Err(Error::Project("The expression oneOf has no value.".into())),
            Expression::OpenOperation => Ok(exists(LEFT_OPEN)),
            Expression::HandlerRunning => Ok("HandlersAreInterrupted(state)".into()),
            Expression::PhpError => Ok("state.phpError /= Null".into()),
            Expression::CancelRequested => Ok("state.cancelRequested".into()),
        }
    }

    fn operation(&self, call: &Call, rule: &str, test: Option<&str>) -> Result<String> {
        let test = test.map_or(String::new(), |test| format!(" /\\ {test}"));

        Ok(exists(&format!("{}{test}", self.call(call, rule)?)))
    }

    pub(super) fn call(&self, call: &Call, rule: &str) -> Result<String> {
        let name = self.known(&call.name, rule)?;

        let origin = self.origin(&format!("{OPERATION_ORIGIN}{}", call.name));
        Ok(format!("~({SENT_SIGNAL}) /\\ state.operations[id].name = {name}{}", fitting(call.arguments.as_ref(), rule, &call.name, origin)))
    }

    pub(super) fn updates(&self, call: &Call, rule: &str, statuses: &str, result: Option<&Value>) -> Result<String> {
        if !self.updates.contains(&call.name.as_str()) {
            return Err(Error::missing(&format!("the rule {rule}"), "update", &call.name, self.updates.clone()));
        }
        self.logged.set(true);
        let result = result.map_or(String::new(), |result| {
            let part = format!("the result {result} of the update {}", call.name);
            format!(" /\\ Fitting(<<state.updates[id].result>>, {}, {})", pattern(std::slice::from_ref(result)), unknown(rule, &part, &[]))
        });
        let matches = format!("Runtime!Matches(state.updates[id].message, {})", message_pattern(call));

        Ok(format!("Cardinality({{id \\in DOMAIN state.updates : state.updates[id].status \\in {statuses} /\\ {matches}{result}}})"))
    }
}

pub fn is_any(value: &Value) -> bool {
    *value == serde_json::json!({ "any": true })
}

pub fn one_of(items: &[Expression]) -> Expression {
    let equals = |other: &Expression| Expression::Equals(Box::new(items[0].clone()), Box::new(other.clone()));

    Expression::Or(items.iter().skip(1).map(equals).collect())
}

fn fitting(arguments: Option<&Vec<Value>>, rule: &str, name: &str, origin: &[String]) -> String {
    let fitting = |arguments: &Vec<Value>| {
        let part = format!("the arguments {} of {name}", Value::Array(arguments.clone()));
        format!(" /\\ Fitting(state.operations[id].args, {}, {})", pattern(arguments), unknown(rule, &part, origin))
    };

    arguments.map_or(String::new(), fitting)
}

pub(super) fn pattern(arguments: &[Value]) -> String {
    format!("[size |-> {}, fixed |-> {}]", arguments.len(), fixed(arguments))
}

fn message_pattern(call: &Call) -> String {
    let size = call.arguments.as_ref().map_or("(-1)".to_string(), |arguments| arguments.len().to_string());

    format!("[name |-> {}, size |-> {size}, fixed |-> {}]", tla::string(&call.name), fixed(call.arguments.as_deref().unwrap_or_default()))
}

fn fixed(arguments: &[Value]) -> String {
    let positions = arguments.iter().enumerate().filter(|(_, argument)| !is_any(argument));
    let fixed: Vec<String> = positions.map(|(index, argument)| format!("({} :> {})", index + 1, tla::literal(argument))).collect();

    if fixed.is_empty() { "<<>>".into() } else { fixed.join(" @@ ") }
}
