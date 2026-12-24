use super::Read;
use super::json::json;
use super::reader::{Frame, Item, Op, Reader, unread};
use crate::ast::{Argument, Expr, Node, Operator, Shape};
use serde_json::{Map, Value};
use std::collections::HashMap;

impl Reader<'_> {
    pub(super) fn expression(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Item> {
        let line = expression.at.line;
        Ok(match &expression.node {
            Node::Null => Item::Php(Value::Null),
            Node::Bool(value) => Item::Php((*value).into()),
            Node::Int(value) => Item::Php((*value).into()),
            Node::String(value) => Item::Php(value.clone().into()),
            Node::Negate(value) => match self.expression(value, frame, ops)? {
                Item::Php(Value::Number(number)) if number.is_i64() => {
                    let value = number.as_i64().unwrap_or_default();
                    Item::Php(value.checked_neg().ok_or_else(|| unread(line, format!("a negation of {value}")))?.into())
                }
                _ => return Err(unread(line, "a negation")),
            },
            Node::Array(items) => {
                let mut entries: Vec<(Value, Value)> = vec![];
                let mut next = 0i128;
                for item in items {
                    let Some(item) = item else { return Err(unread(line, "an empty array item")) };
                    let key = match &item.key {
                        None => Value::from(i64::try_from(next).map_err(|_| unread(line, "an array item after the key 9223372036854775807"))?),
                        Some(key) => self.value(key, frame, ops)?,
                    };
                    if let Some(index) = key.as_i64() {
                        next = next.max(i128::from(index) + 1);
                    } else if !key.is_string() {
                        return Err(unread(line, "an array key that is not an integer or a string"));
                    }
                    let value = self.value(&item.value, frame, ops)?;
                    match entries.iter_mut().find(|(other, _)| *other == key) {
                        Some(entry) => entry.1 = value,
                        None => entries.push((key, value)),
                    }
                }
                Item::Php(if entries.iter().enumerate().all(|(index, (key, _))| key.as_u64() == Some(index as u64)) {
                    entries.into_iter().map(|(_, value)| value).collect()
                } else {
                    entries.into_iter().map(|(key, value)| (key.as_str().map_or_else(|| key.to_string(), String::from), value)).collect::<Map<_, _>>().into()
                })
            }
            Node::ClassConstant { class, name } => {
                let own = class == "self" || *class == self.class.name;
                if name == "class" {
                    return Ok(Item::Php(if own { self.class.name.clone() } else { class.clone() }.into()));
                }
                match self.class.constants.iter().find(|constant| own && constant.name == *name) {
                    Some(constant) => match &constant.value {
                        Some(value) => self.expression(value, &mut Frame { method: frame.method.clone(), helper: true, variables: HashMap::new() }, ops)?,
                        None => return Err(unread(line, format!("the enum case {name}"))),
                    },
                    None => Item::Php(self.project.evaluate(expression, &self.class.name).map_err(|_| unread(line, format!("the constant {class}::{name}")))?),
                }
            }
            Node::Binary(Operator::Concat, left, right) => {
                let left = self.text(left, frame, ops)?;
                Item::Php(format!("{left}{}", self.text(right, frame, ops)?).into())
            }
            Node::Variable(name) => frame.variables.get(name).cloned().ok_or_else(|| unread(line, format!("the undefined variable ${name}")))?,
            Node::Assign(target, value) => {
                let value = self.expression(value, frame, ops)?;
                match &target.node {
                    Node::Variable(name) => frame.variables.insert(name.clone(), value.clone()),
                    Node::Property { owner, name, nullsafe: false } if is_this(owner) => self.properties.insert(name.clone(), value.clone()),
                    _ => return Err(unread(line, "an assignment to this target")),
                };
                value
            }
            Node::Property { owner, name, nullsafe: false } if is_this(owner) => match self.properties.get(name) {
                Some(value) => value.clone(),
                None => match self
                    .class
                    .properties
                    .iter()
                    .find(|property| property.name == *name && !property.is_static)
                    .and_then(|property| property.default.clone())
                {
                    Some(default) => self.expression(&default, frame, ops)?,
                    None => return Err(unread(line, format!("the property ${name} without a value"))),
                },
            },
            Node::StaticMethod { class, name, arguments } => {
                let values = self.arguments(arguments, frame, ops)?;
                self.static_call(class, name, values, frame, ops, line)?
            }
            Node::Method { owner, name, arguments } if is_this(owner) => {
                let values = self.arguments(arguments, frame, ops)?;
                self.own_call(name, values, frame, ops, line)?
            }
            Node::Method { owner, name, arguments } => {
                let owner = self.expression(owner, frame, ops)?;
                let values = self.arguments(arguments, frame, ops)?;
                let line = arguments.first().map_or(line, |argument| argument.value.at.line);
                self.method(owner, name, values, frame, ops, line)?
            }
            Node::Function { name, .. } => return Err(unread(line, format!("the function {name}()"))),
            Node::New { class, .. } => return Err(unread(line, format!("new {class}"))),
            Node::Closure(function) => {
                let variables = match function.shape {
                    Shape::Arrow => frame.variables.clone(),
                    _ => {
                        let mut variables = HashMap::new();
                        for item in &function.uses {
                            if item.by_reference {
                                return Err(unread(line, format!("the reference ${} in a closure", item.name)));
                            }
                            let value = frame.variables.get(&item.name).cloned();
                            variables.insert(item.name.clone(), value.ok_or_else(|| unread(line, format!("the undefined variable ${}", item.name)))?);
                        }
                        variables
                    }
                };
                Item::Closure(function.clone(), variables)
            }
            Node::Invoke { callee, arguments } => {
                let Item::Closure(function, variables) = self.expression(callee, frame, ops)? else {
                    return Err(unread(line, "a call of a value that is not a closure"));
                };
                let values = self.arguments(arguments, frame, ops)?;
                let helper = Frame { method: frame.method.clone(), helper: true, variables };
                self.invoke(&function, helper, values, frame, ops, line)?
            }
            Node::Interpolated(_) => return Err(unread(line, "an interpolated string")),
            Node::Unsupported(name) => return Err(unread(line, *name)),
            _ => return Err(unread(line, "an expression of this kind")),
        })
    }

    pub(super) fn value(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Value> {
        let item = self.expression(expression, frame, ops)?;
        json(item, expression.at.line)
    }

    pub(super) fn text(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<String> {
        match self.value(expression, frame, ops)? {
            Value::String(text) => Ok(text),
            Value::Number(number) if number.is_i64() => Ok(number.to_string()),
            _ => Err(unread(expression.at.line, "a concatenation of a value that is not a string or an integer")),
        }
    }

    pub(super) fn arguments(&mut self, arguments: &[Argument], frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Vec<Item>> {
        arguments
            .iter()
            .map(|argument| match &argument.name {
                Some(name) => Err(unread(argument.value.at.line, format!("the named argument {name}"))),
                None => self.expression(&argument.value, frame, ops),
            })
            .collect()
    }
}

fn is_this(owner: &Expr) -> bool {
    matches!(&owner.node, Node::Variable(name) if name == "this")
}
