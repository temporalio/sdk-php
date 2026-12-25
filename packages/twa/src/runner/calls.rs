use super::Read;
use super::json::{call, expression_of, strings, values_of};
use super::reader::{Frame, Item, Op, Reader, World, unread};
use crate::ast::Function;
use crate::error::{MAX_NESTING, Nesting};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const WORLD: &str = "Temporal\\Twa\\World";
const ACTIVITY: &str = "Temporal\\Twa\\Activity";
const MESSAGE: &str = "Temporal\\Twa\\Message";
const UPDATE: &str = "Temporal\\Twa\\Update";
const VALUE: &str = "Temporal\\Twa\\Value";
const EXPRESSION: &str = "Temporal\\Twa\\Expression";
const RUN: &str = "Temporal\\Twa\\Run";

impl Reader<'_> {
    pub(super) fn static_call(&mut self, class: &str, name: &str, arguments: Vec<Item>, frame: &mut Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
        let node = |value: Value| Ok(Item::Expression(value));
        match (class, name, arguments.as_slice()) {
            (WORLD, "of", [Item::Php(Value::String(class))]) => {
                Ok(Item::World(Box::new(World { class: class.clone(), options: Map::new(), given: Map::new() })))
            }
            (ACTIVITY, "of", [Item::Php(Value::String(name))]) => Ok(Item::Activity(name.clone(), None)),
            (MESSAGE, "of", [Item::Php(Value::String(name))]) => Ok(Item::Message(name.clone(), None)),
            (UPDATE, "of", [Item::Php(Value::String(name))]) => Ok(Item::Update(name.clone(), None)),
            (VALUE, "any", []) => Ok(Item::Php(json!({"any": true}))),
            (RUN, "status", [Item::Php(status @ Value::String(_))]) => node(json!({"status": status})),
            (RUN, "finished" | "cancelRequested", []) => node(json!(name)),
            (RUN, "result" | "property" | "continuation", path) => node(json!({name: strings(path, line)?})),
            (RUN, "query", [Item::Php(Value::String(query))]) => node(json!({"query": query})),
            (RUN, "query", [Item::Php(Value::String(query)), arguments @ ..]) => node(json!({"query": call(query, Some(values_of(arguments, line)?))})),
            (EXPRESSION, "of", [value]) => node(expression_of(value.clone(), line)?),
            ("self", ..) => self.own_call(name, arguments, frame, ops, line),
            (class, ..) if class == self.class.name => self.own_call(name, arguments, frame, ops, line),
            _ => {
                let mut error = unread(line, format!("the call {class}::{name}()"));
                if let Some(import) = [WORLD, ACTIVITY, MESSAGE, UPDATE, VALUE, EXPRESSION, RUN]
                    .into_iter()
                    .find(|full| *full != class && crate::project::short_name(full) == crate::project::short_name(class))
                {
                    error.message.push_str(&format!(" The import is missing. Add use {import};"));
                }
                Err(error)
            }
        }
    }

    pub(super) fn own_call(&mut self, name: &str, arguments: Vec<Item>, frame: &mut Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
        let Some(method) = self.class.methods.iter().find(|method| method.name == name).cloned() else {
            return Err(unread(line, format!("the method {name}()")));
        };
        if self.calls.contains(&method.name) {
            return Err(unread(line, "a recursive call"));
        }
        let Some(_nesting) = Nesting::enter() else {
            return Err(unread(line, format!("calls that are nested deeper than {MAX_NESTING} levels")));
        };
        let helper = Frame { method: method.name.clone(), helper: true, variables: HashMap::new() };
        self.calls.push(method.name.clone());
        let result = self.invoke(&method, helper, arguments, frame, ops, line);
        self.calls.pop();

        result
    }

    pub(super) fn invoke(
        &mut self,
        function: &Function,
        mut helper: Frame,
        arguments: Vec<Item>,
        frame: &mut Frame,
        ops: &mut Vec<Op>,
        line: u32,
    ) -> Read<Item> {
        let name = if function.name.is_empty() { "a closure".to_string() } else { format!("the method {}()", function.name) };
        if arguments.len() > function.parameters.len() {
            return Err(unread(line, format!("{name} with more arguments than parameters")));
        }
        let mut arguments = arguments.into_iter();
        for parameter in &function.parameters {
            let value = match (arguments.next(), &parameter.default) {
                (Some(value), _) => value,
                (None, Some(default)) => self.expression(default, frame, ops)?,
                (None, None) => return Err(unread(line, format!("{name} without the argument ${}", parameter.name))),
            };
            helper.variables.insert(parameter.name.clone(), value);
        }

        Ok(self.body(&function.body, &mut helper, ops)?.unwrap_or(Item::Php(Value::Null)))
    }
}
