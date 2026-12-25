use super::reads::writes;
use super::{CONSTRUCTOR, Compiler, NULL, OPAQUE, unsupported};
use crate::api::{exceptions, getters};
use crate::ast::{Argument, At, ClassKind, Expr, Kind as StatementKind, Node};
use crate::error::Result;
use crate::php::is_php_data;
use crate::project::short_name;
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::{APPLICATION_FAILURE, Kind, NEXUS_FAILURE, TIME_CLASSES, Type, argument};
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn create(&mut self, class: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let created = kind.class.as_deref().unwrap_or(class);
        if self.project.is_own(created) && self.project.method(created, "__destruct")?.is_some() {
            return unsupported(at, format_args!("new object of the class {created} with a destructor"));
        }
        let class = match (kind.kind, &kind.class) {
            (Kind::Deferred, _) => return self.call("deferred", vec![], frame, at),
            (Kind::Throwable, _) => return self.create_throwable(class, arguments, frame, at),
            (Kind::Object, Some(class)) => class,
            (Kind::Opaque, _) if is_php_data(class) && !TIME_CLASSES.contains(&class) || self.project.has_no_source(class)? => {
                return self.foreign_call(&format!("new {}", short_name(class)), class, arguments, frame);
            }
            (Kind::Opaque, _) => {
                return self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
            }
            _ => return unsupported(at, "new object"),
        };
        self.writable(at)?;
        let constructor = self.project.method(class, CONSTRUCTOR)?;
        let values = match &constructor {
            Some(constructor) => match self.arguments(&constructor.scope, constructor, arguments, frame, at)? {
                Some(values) => values,
                None => return Ok(NULL.into()),
            },
            None => {
                if let Some(absent) = self.project.absent_code(class)? {
                    self.foreign_call(&format!("new {}", short_name(class)), &absent.class, arguments, frame)?;
                    self.list_library_call(format!("new {}()", short_name(class)), at)?;
                }
                vec![]
            }
        };
        let mut places = vec![];
        for (name, value) in values {
            let place = self.slot(frame, "argument");
            self.store(&place, &value, at)?;
            places.push((name, place));
        }

        let id = self.slot(frame, "object");
        let fields = tla::fields(&self.fields(class)?);
        self.call_into("new", vec![("fields", fields)], &id, frame, at)?;
        if let Some(constructor) = constructor {
            let environment = self.types.call(class, &constructor, arguments, &frame.environment)?;
            let values: Vec<_> = places.iter().map(|(name, place)| (name.clone(), self.load(place))).collect();
            self.inline(environment, &values, Some(&id), frame, at, Link::Call)?;
        }

        Ok(self.load(&id))
    }

    fn create_throwable(&mut self, class: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if class == NEXUS_FAILURE {
            return unsupported(at, "new NexusOperationFailure()");
        }
        let names: Vec<_> = match self.project.method(class, CONSTRUCTOR)? {
            Some(constructor) => constructor.parameters.iter().map(|parameter| parameter.name.clone()).collect(),
            None => ["message", "code", "previous"].map(Into::into).to_vec(),
        };
        let position = |name: &str| names.iter().position(|other| other == name);
        let given = |name: &str| position(name).and_then(|position| argument(arguments, position, name));
        let given: Vec<_> = ["message", "type", "nonRetryable", "previous"].into_iter().filter_map(|name| Some((name, given(name)?))).collect();
        let operands = self.values(arguments, frame)?;
        let mut values = HashMap::new();
        for (name, expression) in given {
            let index = arguments.iter().position(|argument| std::ptr::eq(&argument.value, expression)).unwrap_or_default();
            let kind = self.types.of(expression, &frame.environment)?;
            let is_text = kind.kind == Kind::String && !kind.nullable;
            if name == "message" && !is_text && !kind.is(&[Kind::Never]) && !kind.is_opaque() {
                return unsupported(&expression.at, "argument that can fail the type of the parameter $message");
            }
            values.insert(name, if kind.is_opaque() { OPAQUE.into() } else { operands[index].clone() });
        }
        let is_application = self.project.is_a(class, APPLICATION_FAILURE)?;
        let has_application_message = is_application && !exceptions::has_own_constructor(self.project, class)?;
        let is_own = !has_application_message && !class.starts_with("Temporal\\") && self.project.method(class, CONSTRUCTOR)?.is_some();
        if is_own {
            let named = names.iter().enumerate().filter_map(|(position, name)| {
                let index = arguments.iter().position(|argument| argument.name.as_ref() == Some(name));
                let index = index.or_else(|| arguments.get(position).filter(|argument| argument.name.is_none()).map(|_| position))?;
                let is_known = self.types.of(&arguments[index].value, &frame.environment).is_ok_and(|kind| !kind.is_opaque());
                Some((name.clone(), if is_known { operands[index].clone() } else { OPAQUE.into() }))
            });
            values = self.given_to_the_exception(class, named.collect(), at)?;
        }
        let message = match values.get("message") {
            None if is_own => OPAQUE.into(),
            None => tla::string(""),
            Some(message) if has_application_message => {
                let (Some(kind), Some(retryable)) = (values.get("type"), values.get("nonRetryable")) else {
                    return unsupported(at, "ApplicationFailure without the argument type or nonRetryable");
                };
                let parts = [kind, message, retryable];
                if parts.contains(&&OPAQUE.to_string()) { OPAQUE.into() } else { format!("ApplicationMessage({}, {}, {})", parts[0], parts[1], parts[2]) }
            }
            Some(message) => message.clone(),
        };
        if message == OPAQUE {
            self.types.learn_message(class);
        }

        let details = if has_application_message { getters::created(&values) } else { None };
        let failure = format!("Throwable({}, {message}, {})", self.throwable(class)?, values.remove("previous").unwrap_or_else(|| NULL.into()));

        let is_sent_as_parent = is_application && class != APPLICATION_FAILURE;
        let failure = if is_sent_as_parent { format!("([sent |-> \"ApplicationFailure\"] @@ {failure})") } else { failure };

        Ok(details.map_or_else(|| failure.clone(), |details| format!("Described({failure}, {details})")))
    }

    fn given_to_the_exception(&self, class: &str, values: HashMap<String, String>, at: &At) -> Result<HashMap<&'static str, String>> {
        let Some(constructor) = self.project.method(class, CONSTRUCTOR)? else {
            return Ok(["message", "previous"].into_iter().filter_map(|name| Some((name, values.get(name)?.clone()))).collect());
        };
        let scope = constructor.scope.clone();
        let given = constructor.body.iter().find_map(|statement| match &statement.kind {
            StatementKind::Expression(Expr { node: Node::StaticMethod { class, name, arguments }, .. })
                if class == "parent" && name.eq_ignore_ascii_case(CONSTRUCTOR) =>
            {
                Some(arguments)
            }
            _ => None,
        });
        let Some(given) = given else { return Ok(HashMap::from([("message", OPAQUE.into())])) };
        let value = |expression: &Expr| match (self.project.evaluate(expression, &scope), &expression.node) {
            (Ok(Value::String(text)), _) => tla::string(&text),
            (Ok(Value::Null), _) => NULL.into(),
            (_, Node::Variable(name)) if !constructor.body.iter().any(|statement| statement.expressions().iter().any(|part| writes(part, name))) => {
                let parameter = constructor.parameters.iter().find(|parameter| &parameter.name == name);
                let default = parameter.and_then(|parameter| parameter.default.as_ref()).map(|default| self.project.evaluate(default, &scope));
                values.get(name).cloned().unwrap_or_else(|| match default {
                    Some(Ok(Value::String(text))) => tla::string(&text),
                    Some(Ok(Value::Null)) => NULL.into(),
                    _ => OPAQUE.into(),
                })
            }
            _ => OPAQUE.into(),
        };
        let mut parent = String::new();
        for name in &self.project.class(&scope)?.parents {
            if parent.is_empty() && self.project.find(name)?.is_none_or(|class| class.kind == ClassKind::Class) {
                parent.clone_from(name);
            }
        }
        let names: Vec<String> = match self.project.method(&parent, CONSTRUCTOR)? {
            Some(constructor) => constructor.parameters.iter().map(|parameter| parameter.name.clone()).collect(),
            None => ["message", "code", "previous"].map(Into::into).to_vec(),
        };
        let given = names.into_iter().enumerate().filter_map(|(position, name)| Some((name.clone(), value(argument(given, position, &name)?)))).collect();
        let result = self.given_to_the_exception(&parent, given, at)?;
        if result.get("previous").is_some_and(|previous| previous == OPAQUE) {
            return unsupported(at, format_args!("previous exception that the constructor of {class} changes"));
        }

        Ok(result)
    }
}
