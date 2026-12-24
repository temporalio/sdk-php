use crate::ast::{Argument, Class, ClassKind, Expr, Function, Kind, Node, Operator, Shape, Statement};
use crate::cache;
use crate::error::{Error, MAX_NESTING, Nesting, Result, caught};
use crate::model::{Cases, Classed, MEMORY, Outcome, cores, units};
use crate::options::{Engine, ModelOptions};
use crate::project::Project;
use crate::report::{block, escaped, verdict};
use crate::rules::Verdict;
use crate::run::{PATHS, run};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

const WORLD: &str = "Temporal\\Twa\\World";
const ACTIVITY: &str = "Temporal\\Twa\\Activity";
const MESSAGE: &str = "Temporal\\Twa\\Message";
const UPDATE: &str = "Temporal\\Twa\\Update";
const VALUE: &str = "Temporal\\Twa\\Value";
const EXPRESSION: &str = "Temporal\\Twa\\Expression";
const RUN: &str = "Temporal\\Twa\\Run";
const STANDARD: [(&str, &str); 7] = [
    ("assertCanFinish", "StandardCanFinish"),
    ("assertFinishes", "StandardFinishes"),
    ("assertNoOpenOperationAtTheEnd", "StandardNoOpenOperationAtTheEnd"),
    ("assertNoPhpError", "StandardNoPhpError"),
    ("assertHandlersFinishAtTheEnd", "StandardHandlersFinishAtTheEnd"),
    ("assertEachOperationStarts", "StandardStarts_"),
    ("assertSound", "Standard"),
];

pub struct RuleFile {
    pub path: PathBuf,
    pub tests: Vec<Test>,
    pub assertions: Vec<Assertion>,
}

pub struct Test {
    pub class: String,
    pub method: String,
    pub line: u32,
    program: std::result::Result<Vec<Op>, String>,
}

pub struct Assertion {
    pub class: String,
    pub options: Value,
    pub line: u32,
    checks: &'static str,
}

enum Op {
    Assert(usize),
    Return,
}

#[derive(Clone)]
enum Item {
    Php(Value),
    World(Box<World>),
    Expression(Value),
    Activity(String, Option<Vec<Value>>),
    Message(String, Option<Vec<Value>>),
    Update(String, Option<Vec<Value>>),
    Closure(Rc<Function>, HashMap<String, Item>),
}

#[derive(Clone)]
struct World {
    class: String,
    options: Map<String, Value>,
    given: Map<String, Value>,
}

struct Frame {
    method: String,
    helper: bool,
    variables: HashMap<String, Item>,
}

struct Unread {
    line: u32,
    message: String,
}

type Read<T> = std::result::Result<T, Unread>;

fn unread(line: u32, construct: impl Into<String>) -> Unread {
    Unread { line, message: format!("uses {}, which the runner does not read.", construct.into()) }
}

struct Reader<'a> {
    project: &'a Project,
    class: &'a Class,
    assertions: Vec<Assertion>,
    properties: HashMap<String, Item>,
    calls: Vec<String>,
}

pub fn read(project: &Project, path: &Path) -> Result<RuleFile> {
    let (classes, _) = crate::parser::parse(path, &project.directory)?;
    let mut file = RuleFile { path: path.to_path_buf(), tests: vec![], assertions: vec![] };
    for class in classes.iter().filter(|class| class.kind == ClassKind::Class) {
        let mut reader = Reader { project, class, assertions: std::mem::take(&mut file.assertions), properties: HashMap::new(), calls: vec![] };
        for method in class.methods.iter().filter(|method| method.is_public && method.name.starts_with("test")) {
            let first = reader.assertions.len();
            let program = reader.test(method).map_err(|unread| {
                reader.assertions.truncate(first);
                format!("The rule file {}:{} {}", path.display(), unread.line, unread.message)
            });
            file.tests.push(Test { class: class.name.clone(), method: method.name.clone(), line: method.at.line, program });
        }
        file.assertions = reader.assertions;
    }

    Ok(file)
}

impl Reader<'_> {
    fn test(&mut self, method: &Function) -> Read<Vec<Op>> {
        self.properties.clear();
        if !method.parameters.is_empty() {
            return Err(unread(method.at.line, "a test method with parameters"));
        }
        let mut ops = vec![];
        self.body(&method.body, &mut Frame { method: method.name.clone(), helper: false, variables: HashMap::new() }, &mut ops)?;

        Ok(ops)
    }

    fn body(&mut self, statements: &[Statement], frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Option<Item>> {
        for statement in statements {
            let line = statement.at.line;
            match &statement.kind {
                Kind::Expression(expression) => {
                    self.expression(expression, frame, ops)?;
                }
                Kind::Return(Some(value)) => return Ok(Some(self.expression(value, frame, ops)?)),
                Kind::Return(None) => {
                    if !frame.helper {
                        ops.push(Op::Return);
                    }
                    return Ok(None);
                }
                Kind::Nothing | Kind::Label(_) => {}
                Kind::Goto(_) => return Err(unread(line, "a goto statement")),
                Kind::Try { .. } => return Err(unread(line, "a try statement")),
                Kind::If { .. } => return Err(unread(line, "an if statement")),
                Kind::For { .. } | Kind::DoWhile { .. } => return Err(unread(line, "a loop")),
                Kind::Foreach { .. } => return Err(unread(line, "a foreach statement")),
                Kind::Switch { .. } => return Err(unread(line, "a switch statement")),
                Kind::Break(_) | Kind::Continue(_) => return Err(unread(line, "a break or continue statement")),
                Kind::Unset(_) => return Err(unread(line, "unset")),
                Kind::Block(_) => return Err(unread(line, "a block")),
                Kind::Unsupported(name) => return Err(unread(line, *name)),
            }
        }

        Ok(None)
    }

    fn expression(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Item> {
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

    fn value(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Value> {
        let item = self.expression(expression, frame, ops)?;
        json(item, expression.at.line)
    }

    fn text(&mut self, expression: &Expr, frame: &mut Frame, ops: &mut Vec<Op>) -> Read<String> {
        match self.value(expression, frame, ops)? {
            Value::String(text) => Ok(text),
            Value::Number(number) if number.is_i64() => Ok(number.to_string()),
            _ => Err(unread(expression.at.line, "a concatenation of a value that is not a string or an integer")),
        }
    }

    fn arguments(&mut self, arguments: &[Argument], frame: &mut Frame, ops: &mut Vec<Op>) -> Read<Vec<Item>> {
        arguments
            .iter()
            .map(|argument| match &argument.name {
                Some(name) => Err(unread(argument.value.at.line, format!("the named argument {name}"))),
                None => self.expression(&argument.value, frame, ops),
            })
            .collect()
    }

    fn static_call(&mut self, class: &str, name: &str, arguments: Vec<Item>, frame: &mut Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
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
            (RUN, "finished", []) => node(json!("finished")),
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

    fn own_call(&mut self, name: &str, arguments: Vec<Item>, frame: &mut Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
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

    fn invoke(&mut self, function: &Function, mut helper: Frame, arguments: Vec<Item>, frame: &mut Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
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

    fn method(&mut self, owner: Item, name: &str, arguments: Vec<Item>, frame: &Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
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

    fn world(&mut self, mut world: World, name: &str, arguments: Vec<Item>, frame: &Frame, ops: &mut Vec<Op>, line: u32) -> Read<Item> {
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
                if kind == "failures" && values.iter().any(|value| !value.is_string()) {
                    return Err(Unread { line, message: format!("calls {name}() with an invalid failure. Use a string for each failure") });
                }
                if matches!(kind.as_str(), "signals" | "updates") {
                    if values.is_empty() && prefix == "with" {
                        values.push(json!([]));
                    }
                    let handler = self.project.workflow(&world.class).ok().and_then(|workflow| {
                        let methods = if kind == "signals" { workflow.signals } else { workflow.updates };
                        let (_, method) = methods.into_iter().find(|(alias, _)| alias == &operation)?;
                        self.project.method(&world.class, &method).ok().flatten()
                    });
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
                        if let Some(method) = &handler {
                            let count = method.parameters.iter().rposition(|p| p.default.is_none() && !p.variadic).map_or(0, |last| last + 1);
                            if args.len() < count {
                                let unit = if count == 1 { "argument" } else { "arguments" };
                                return Err(Unread {
                                    line,
                                    message: format!("calls {name}() with too few arguments for {}(). The method needs {count} {unit}", method.name),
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
            (_, []) if STANDARD.iter().any(|(method, ..)| *method == name) => {
                let (_, checks) = STANDARD.iter().find(|(method, ..)| *method == name).copied().unwrap_or_default();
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

    fn rule(&mut self, world: &World, kind: Value, frame: &Frame, ops: &mut Vec<Op>, line: u32) {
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

fn is_this(owner: &Expr) -> bool {
    matches!(&owner.node, Node::Variable(name) if name == "this")
}

fn json(item: Item, line: u32) -> Read<Value> {
    match item {
        Item::Php(value) | Item::Expression(value) => Ok(value),
        _ => Err(unread(line, "an object that is not a value or an expression")),
    }
}

fn values_of(items: &[Item], line: u32) -> Read<Vec<Value>> {
    items.iter().map(|item| json(item.clone(), line)).collect()
}

fn call(name: &str, arguments: Option<Vec<Value>>) -> Value {
    match arguments {
        None => name.into(),
        Some(arguments) => json!({"name": name, "arguments": arguments}),
    }
}

fn expression_of(item: Item, line: u32) -> Read<Value> {
    match item {
        Item::Expression(node) => Ok(node),
        item => Ok(json!({"value": json(item, line)?})),
    }
}

fn strings(items: &[Item], line: u32) -> Read<Vec<Value>> {
    items
        .iter()
        .map(|item| match item {
            Item::Php(text @ Value::String(_)) => Ok(text.clone()),
            _ => Err(unread(line, "a path item that is not a string")),
        })
        .collect()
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

struct Group {
    class: String,
    world: Map<String, Value>,
    rules: Map<String, Value>,
    standard: Option<Value>,
    members: Vec<(usize, usize)>,
}

impl Group {
    fn options(&self) -> Value {
        let mut options = self.world.clone();
        if !self.rules.is_empty() {
            options.insert("rules".into(), self.rules.clone().into());
        }
        if let Some(standard) = &self.standard {
            options.insert("standard".into(), standard.clone());
        }
        options.into()
    }

    fn outcomes(&self, outcomes: &[Outcome], assertion: &Assertion) -> std::result::Result<Vec<Outcome>, String> {
        let rule = assertion.options["rules"].as_object().and_then(|rules| rules.keys().next());
        let selected: Vec<Outcome> = outcomes
            .iter()
            .filter(|outcome| match rule {
                Some(rule) => outcome.rule == *rule,
                None => !self.rules.contains_key(&outcome.rule),
            })
            .filter(|outcome| outcome.check.starts_with(assertion.checks))
            .cloned()
            .collect();
        match selected.iter().find(|outcome| outcome.verdict == Verdict::Error) {
            Some(outcome) => Err(outcome.message.clone().unwrap_or_default()),
            None => Ok(selected),
        }
    }
}

fn grouped(files: &[RuleFile], members: impl IntoIterator<Item = (usize, usize)>, single: bool) -> Vec<Group> {
    let mut groups: Vec<Group> = vec![];
    for (file, index) in members {
        let assertion = &files[file].assertions[index];
        let mut world = assertion.options.as_object().cloned().unwrap_or_default();
        let rules = world.remove("rules").and_then(|rules| rules.as_object().cloned()).unwrap_or_default();
        let standard = world.remove("standard");
        let fits = |group: &Group| {
            !single
                && group.class == assertion.class
                && group.world == world
                && rules.keys().all(|name| !group.rules.contains_key(name))
                && (standard.is_none() || group.standard.is_none() || group.standard == standard)
        };
        match groups.iter_mut().find(|group| fits(group)) {
            Some(group) => {
                group.rules.extend(rules);
                group.standard = group.standard.take().or(standard);
                group.members.push((file, index));
            }
            None => groups.push(Group { class: assertion.class.clone(), world, rules, standard, members: vec![(file, index)] }),
        }
    }

    groups
}

fn evaluate(
    project: &Project,
    groups: &[Group],
    output: &Path,
    first: usize,
    engine: bool,
    seconds: Option<u64>,
    memory: Option<u32>,
) -> Vec<Result<Vec<Outcome>>> {
    let mut results: Vec<Option<Result<Vec<Outcome>>>> = groups.iter().map(|_| None).collect();
    let mut parsed = vec![];
    for (index, group) in groups.iter().enumerate() {
        match serde_json::from_value::<ModelOptions>(group.options()) {
            Ok(options) => parsed.push((index, group, ModelOptions { cache: Some(output.join(cache::DIRECTORY)), seconds, memory, ..options })),
            Err(error) => results[index] = Some(Err(Error::Project(error.to_string()))),
        }
    }
    let memory = parsed.iter().map(|(_, _, options)| options.memory.unwrap_or(MEMORY)).min().unwrap_or(MEMORY);
    let units = units(memory, parsed.len());
    let mut jobs = vec![];
    for (index, group, mut options) in parsed {
        options.parallel_checks = u32::try_from(units).unwrap_or(u32::MAX);
        match Cases::convert(project, &group.class, &options) {
            Ok(cases) => jobs.push((index, cases)),
            Err(Error::Unsupported { .. }) if engine => results[index] = Some(run(project, &group.class, &options, PATHS)),
            Err(error) => results[index] = Some(Err(error)),
        }
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let threads: Vec<_> = (0..units.min(cores()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = vec![];
                    while let Some((index, cases)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        done.push((*index, caught(|| cases.check(&output.join((first + index).to_string())))));
                    }
                    done
                })
            })
            .collect();
        for (index, result) in threads.into_iter().flat_map(|thread| thread.join().unwrap_or_default()) {
            results[index] = Some(result);
        }
    });

    results.into_iter().map(|result| result.unwrap_or_else(|| Err(Error::Project("The check did not run.".into())))).collect()
}

enum Status {
    Passed,
    Failed(usize),
    Error(String),
}

type Results = Vec<Vec<std::result::Result<Vec<Outcome>, String>>>;

fn execute(ops: &[Op], results: &[std::result::Result<Vec<Outcome>, String>], executed: &mut Vec<usize>) -> Status {
    for op in ops {
        let Op::Assert(index) = op else { break };
        executed.push(*index);
        match &results[*index] {
            Err(error) => return Status::Error(error.clone()),
            Ok(outcomes) if outcomes.iter().any(|outcome| !outcome.passed) => return Status::Failed(*index),
            Ok(_) => {}
        }
    }

    Status::Passed
}

pub struct Report {
    project: PathBuf,
    output: PathBuf,
    files: Vec<RuleFile>,
    results: Results,
    statuses: Vec<Vec<(Status, Vec<usize>)>>,
    shown: Vec<Vec<ModelOptions>>,
    seconds: f64,
}

pub fn test(directory: &Path, rules: &Path, output: &Path, engine: bool, seconds: Option<u64>, memory: Option<u32>) -> Result<Report> {
    let start = Instant::now();
    let paths = match rules.is_dir() {
        true => crate::project::walk(rules)?.into_iter().filter(|path| path.to_string_lossy().ends_with("Test.php")).collect(),
        false => vec![rules.to_path_buf()],
    };
    let project = Project::open(directory)?;
    let files = paths.iter().map(|path| read(&project, path)).collect::<Result<Vec<_>>>()?;
    let mut results: Results = files.iter().map(|file| file.assertions.iter().map(|_| Err(String::new())).collect()).collect();
    let members = files.iter().enumerate().flat_map(|(file, item)| (0..item.assertions.len()).map(move |index| (file, index)));
    let groups = grouped(&files, members, false);
    let mut retry = vec![];
    for (group, result) in groups.iter().zip(evaluate(&project, &groups, output, 0, engine, seconds, memory)) {
        match result {
            Ok(outcomes) => {
                for &(file, index) in &group.members {
                    results[file][index] = group.outcomes(&outcomes, &files[file].assertions[index]);
                }
            }
            Err(error) if group.members.len() > 1 && !matches!(error, Error::Unsupported { .. }) => retry.extend(group.members.iter().copied()),
            Err(error) => {
                for &(file, index) in &group.members {
                    results[file][index] = Err(error.to_string());
                }
            }
        }
    }
    let singles = grouped(&files, retry, true);
    for (group, result) in singles.iter().zip(evaluate(&project, &singles, output, groups.len(), engine, seconds, memory)) {
        let (file, index) = group.members[0];
        results[file][index] = result.map_err(|error| error.to_string()).and_then(|outcomes| group.outcomes(&outcomes, &files[file].assertions[index]));
    }
    let mut shown = vec![];
    for (file, item) in files.iter().enumerate() {
        let mut items = vec![];
        for (index, assertion) in item.assertions.iter().enumerate() {
            let mut options: ModelOptions = serde_json::from_value(assertion.options.clone()).unwrap_or_default();
            let traced = results[file][index].iter().flatten().find(|outcome| !outcome.trace.is_empty());
            if let Some(arguments) = traced.and_then(|outcome| outcome.start_arguments(&project, &assertion.class, &options).ok()) {
                options.arguments = arguments;
            }
            items.push(options);
        }
        shown.push(items);
    }
    let mut statuses = vec![];
    for (file, item) in files.iter().enumerate() {
        let mut items = vec![];
        for test in &item.tests {
            let mut executed = vec![];
            let status = match &test.program {
                Err(error) => Status::Error(error.clone()),
                Ok(ops) => execute(ops, &results[file], &mut executed),
            };
            items.push((status, executed));
        }
        statuses.push(items);
    }

    let report =
        Report { project: directory.to_path_buf(), output: output.to_path_buf(), files, results, statuses, shown, seconds: start.elapsed().as_secs_f64() };
    std::fs::create_dir_all(output)?;
    for (number, (item, file, _, status, _)) in report.tests().enumerate() {
        if let Status::Failed(index) = status {
            let mut options = item.assertions[*index].options.clone();
            if report.results[file][*index].iter().flatten().any(|outcome| outcome.engine == Engine::Run) {
                options["engine"] = json!("run");
            }
            if let Some(seconds) = seconds {
                options["seconds"] = json!(seconds);
            }
            if let Some(memory) = memory {
                options["memory"] = json!(memory);
            }
            std::fs::write(report.repeat_path(number).with_extension("json"), options.to_string())?;
        }
    }

    Ok(report)
}

impl Report {
    fn tests(&self) -> impl Iterator<Item = (&RuleFile, usize, &Test, &Status, &Vec<usize>)> {
        self.files.iter().enumerate().flat_map(move |(file, item)| {
            item.tests.iter().zip(&self.statuses[file]).map(move |(test, (status, executed))| (item, file, test, status, executed))
        })
    }

    fn count(&self) -> [usize; 3] {
        let mut counts = [0; 3];
        for (.., status, _) in self.tests() {
            counts[match status {
                Status::Passed => 0,
                Status::Failed(..) => 1,
                Status::Error(_) => 2,
            }] += 1;
        }
        counts
    }

    fn repeat_path(&self, number: usize) -> PathBuf {
        self.output.join(format!("test-{}", number + 1))
    }

    fn failure(&self, item: &RuleFile, file: usize, index: usize, number: usize) -> Vec<String> {
        let mut lines = vec![format!("  {}:{}", item.path.display(), item.assertions[index].line)];
        for outcome in self.results[file][index].iter().flatten().filter(|outcome| !outcome.passed) {
            lines.extend(block(outcome, &verdict(outcome), &self.shown[file][index]));
        }
        let repeat = self.repeat_path(number);
        let arguments = [
            self.project.display().to_string(),
            item.assertions[index].class.clone(),
            repeat.display().to_string(),
            repeat.with_extension("json").display().to_string(),
        ];
        lines.push(format!("  Repeat the check: twa check --text {}", arguments.map(|argument| format!("'{}'", argument.replace('\'', "'\\''"))).join(" ")));
        lines.iter().map(|line| escaped(line)).collect()
    }

    pub fn passed(&self) -> bool {
        self.count()[0] == self.tests().count()
    }

    pub fn exit_code(&self) -> u8 {
        let mut code = 0;
        for (_, file, _, status, _) in self.tests() {
            match status {
                Status::Passed => {}
                Status::Error(_) => code = 2,
                Status::Failed(index) => {
                    for outcome in self.results[file][*index].iter().flatten() {
                        match outcome.verdict {
                            Verdict::Violated | Verdict::Vacuous => return 1,
                            Verdict::Undetermined | Verdict::Possible if code == 0 => code = 3,
                            _ => {}
                        }
                    }
                }
            }
        }
        code
    }

    pub fn json(&self) -> Value {
        let mut tests = vec![];
        for (number, (item, file, test, status, executed)) in self.tests().enumerate() {
            let mut assertions = vec![];
            for &index in executed {
                for outcome in self.results[file][index].iter().flatten() {
                    let assertion = &item.assertions[index];
                    let outcome = json!({
                        "line": assertion.line,
                        "check": outcome.check,
                        "verdict": outcome.verdict,
                        "message": outcome.message,
                        "engine": outcome.engine,
                        "trace": outcome.trace,
                    });
                    assertions.push(json!(Classed { class: &assertion.class, outcome }));
                }
            }
            let mut entry = json!({
                "file": item.path.display().to_string(),
                "class": test.class,
                "method": test.method,
                "line": test.line,
                "passed": matches!(status, Status::Passed),
                "assertions": assertions,
            });
            match status {
                Status::Error(error) => entry["error"] = json!(error),
                Status::Failed(index) => entry["failure"] = json!(self.failure(item, file, *index, number).join("\n")),
                Status::Passed => {}
            }
            tests.push(entry);
        }
        let [passed, failed, errors] = self.count();
        json!({"tests": tests, "summary": {"tests": passed + failed + errors, "passed": passed, "failed": failed, "errors": errors, "seconds": self.seconds}})
    }

    pub fn text(&self) -> String {
        let mut lines = vec![];
        for (number, (item, file, test, status, _)) in self.tests().enumerate() {
            let name = format!("{}::{}", test.class, test.method);
            match status {
                Status::Passed => lines.push(escaped(&format!("ok      {name}"))),
                Status::Error(error) => {
                    lines.push(escaped(&format!("ERROR   {name}")));
                    lines.push(escaped(&format!("  {error}")));
                }
                Status::Failed(index) => {
                    lines.push(escaped(&format!("FAILED  {name}")));
                    lines.extend(self.failure(item, file, *index, number));
                }
            }
        }
        let [passed, failed, errors] = self.count();

        format!("{}\n\n{} tests: {passed} passed, {failed} failed, {errors} errors", lines.join("\n"), passed + failed + errors)
    }
}
