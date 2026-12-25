use super::frame::{Bound, Frame, Held, closure_object};
use super::object::{self, Class, Closure, Function, Target, title};
use super::types::function_title;
use super::{Engine, Outcome};
use crate::host::Stop;
use crate::value::{Array, Name, Object, Slot, Value, cell};
use std::cell::RefCell;
use std::rc::Rc;
use twa_php::declaration::{ClassKind, Type};
use twa_php::source;

const LANGUAGE: &[u8] = include_bytes!("language.php");
const VERSION: &str = "8.4.10";

fn unescaped(text: &str) -> String {
    text.trim_matches('"').replace("\\\\", "\u{1}").replace("\\n", "\n").replace('\u{1}', "\\")
}

fn constant_value(kind: &str, text: &str) -> Value {
    match kind {
        "integer" => Value::Int(text.parse().unwrap_or(0)),
        "double" => Value::Float(text.parse().unwrap_or(f64::NAN)),
        "boolean" => Value::Bool(text == "1"),
        "string" => unescaped(text).into(),
        _ => Value::Null,
    }
}

pub fn language() -> source::Compiled {
    let Ok(compiled) = source::compile(LANGUAGE, &"".into(), 0) else { panic!("the classes of the language") };

    compiled
}

impl Engine<'_> {
    pub fn boot(&mut self) -> Outcome<()> {
        for line in include_str!("constants.txt").lines() {
            let mut words = line.splitn(3, ' ');
            if let (Some(name), Some(kind), Some(text)) = (words.next(), words.next(), words.next()) {
                self.constants.insert(name.into(), constant_value(kind, text));
            }
        }
        for (name, value) in [("PHP_VERSION", VERSION.into()), ("PHP_MINOR_VERSION", Value::Int(4)), ("PHP_RELEASE_VERSION", Value::Int(10))] {
            self.constants.insert(name.into(), value);
        }
        self.constants.insert("PHP_VERSION_ID".into(), Value::Int(80410));
        let compiled = language();
        self.compiled.extend(compiled.functions.into_iter().map(Rc::new));
        let activation = self.main_activation(Some(&"".into()), false);
        self.stack.push(activation.clone());
        let mut frame = self.frame(compiled.main, activation)?;
        self.execute(&mut frame)?;
        self.stack.clear();
        self.steps = 0;

        Ok(())
    }

    pub fn native(&mut self, function: &Rc<Function>, frame: &Frame) -> Outcome<Held> {
        let argument = |position: usize| {
            let parameter = frame.routine.parameters.get(position);

            parameter.and_then(|parameter| frame.find(parameter.slot)).map_or(Value::Null, |cell| cell.borrow().clone())
        };
        let name = function.name.to_ascii_lowercase();
        let Some(this) = frame.activation.this.clone() else { return self.native_static(&name, frame, argument) };
        if this.generator().is_some() {
            return self.generator_method(&this, &name, Some(argument(0))).map(Held::Value);
        }
        if let Some(closure) = this.closure() {
            return match &*name {
                "bindto" => self.bind_closure(&this, &closure, &argument(0), &argument(1)).map(Held::Value),
                _ => self.call_closure(&this, &closure, &argument(0), &argument(1)),
            };
        }
        match &*name {
            "__construct" => self.construct_error(function, frame, &this, argument),
            "gettraceasstring" => {
                let trace = self.root_field(&this, "trace");

                self.trace_text(&trace).map(|text| Held::Value(Value::Text(text.into())))
            }
            "__tostring" => self.error_text(&this).map(Held::Value),
            _ => Err(self.unknown("MethodCall", format!("the method {} of PHP", function.name))),
        }
    }

    fn native_static(&mut self, name: &str, frame: &Frame, argument: impl Fn(usize) -> Value) -> Outcome<Held> {
        let value = match name {
            "bind" => {
                let Value::Object(object) = argument(0) else { return Ok(Held::Empty) };
                let Some(closure) = object.closure() else { return Ok(Held::Empty) };

                self.bind_closure(&object, &closure, &argument(1), &argument(2))?
            }
            "fromcallable" => {
                let caller = self.stack.pop();
                let bound = self.called(&argument(0));
                self.stack.extend(caller);

                match bound {
                    Err(Stop::Thrown(error)) => return Err(self.callable_error(error)),
                    bound => self.closure_from(bound?)?,
                }
            }
            name => {
                let Some(class) = frame.activation.scope.clone() else { return Err(self.unknown("MethodCall", "a method of an enum")) };

                self.enum_method(&class, name, argument(0))?
            }
        };

        Ok(Held::Value(value))
    }

    fn callable_error(&mut self, error: Value) -> Stop {
        let Value::Object(object) = &error else { return Stop::Thrown(error) };
        if &*object.class.name != "Error" {
            return Stop::Thrown(error);
        }
        let Value::Text(message) = self.field(object, "message") else { return Stop::Thrown(error) };
        match String::from_utf8_lossy(&message).strip_prefix("Non-static") {
            Some(rest) => self.type_error(format!("Failed to create closure from callable: non-static{rest}")),
            None => self.unknown("MethodCall", "the text of the error for a value that is not callable"),
        }
    }

    fn enum_method(&mut self, class: &Rc<Class>, name: &str, value: Value) -> Outcome<Value> {
        let mut cases = Array::default();
        if name == "cases" {
            for constant in class.constants.values().filter(|constant| constant.is_case) {
                cases.push(Slot::Value(self.constant_value(class, constant, "self")?));
            }

            return Ok(cases.into());
        }
        let is_text = matches!(class.linked.declaration.backing, Some(Type::Text));
        let given = value.value_name();
        let is_strict = self.stack.iter().rev().nth(1).is_some_and(|caller| caller.is_strict);
        let method = format!("{}::{}()", class.name, if name == "from" { "from" } else { "tryFrom" });
        let either = Type::Union(vec![Type::Text, Type::Int]);
        let value = if value.is_null() && !is_strict {
            self.deprecate(format!("{method}: Passing null to parameter #1 ($value) of type {either} is deprecated"))?;

            Value::Int(0)
        } else {
            value
        };
        let hint = match (is_text, is_strict) {
            (false, _) => Type::Int,
            (true, true) => Type::Text,
            (true, false) => either,
        };
        let Some(value) = self.fit(value, &hint, None, None, is_strict)? else {
            return Err(self.type_error(format!("{method}: Argument #1 ($value) must be of type {hint}, {given} given")));
        };
        let value = if is_text { Value::Text(self.text_of(&value)?) } else { value };
        self.check_cases(class)?;
        for constant in class.constants.values().filter(|constant| constant.is_case) {
            if let Value::Object(object) = self.constant_value(class, constant, "self")?
                && self.is_identical(&self.field(&object, "value"), &value)?
            {
                return Ok(Value::Object(object));
            }
        }
        if name == "tryfrom" {
            return Ok(Value::Null);
        }
        let text = self.text_of(&value)?;
        let text = String::from_utf8_lossy(&text);
        let text = if is_text { format!("\"{text}\"") } else { text.into_owned() };

        Err(self.throw("ValueError", format!("{text} is not a valid backing value for enum {}", class.name)))
    }

    pub fn set_root_field(&self, object: &Object, name: &str, value: Value) {
        if let Some(position) = root_position(object, name) {
            object.fields.borrow_mut()[position] = object::Field::Set(Slot::Value(value));
        }
    }

    pub fn root_field(&self, object: &Object, name: &str) -> Value {
        match root_position(object, name).map(|position| object.fields.borrow()[position].clone()) {
            Some(object::Field::Set(slot)) => slot.value(),
            _ => Value::Null,
        }
    }

    fn construct_error(&mut self, function: &Function, frame: &Frame, this: &Object, argument: impl Fn(usize) -> Value) -> Outcome<Held> {
        let count = frame.activation.arguments.borrow().len();
        for (position, parameter) in function.signature.parameters.iter().enumerate() {
            let value = argument(position);
            let is_default = matches!(&value, Value::Null | Value::Int(0)) || matches!(&value, Value::Text(text) if text.is_empty());
            if position >= count && is_default {
                continue;
            }
            match &*parameter.name {
                "filename" if value.is_null() => {}
                "filename" => {
                    self.set_field(this, "file", value);
                    if argument(position + 1).is_null() {
                        self.set_field(this, "line", Value::Int(0));
                    }
                }
                "line" | "previous" if value.is_null() => {}
                "severity" if position >= count => {}
                "previous" => self.set_root_field(this, "previous", value),
                _ => drop(self.assign_property(this, &parameter.name, value)?),
            }
        }

        Ok(Held::Empty)
    }

    fn error_text(&mut self, error: &Object) -> Outcome<Value> {
        let mut result: Vec<u8> = vec![];
        let mut current = Some(error.clone());
        let mut seen = vec![];
        while let Some(error) = current {
            if seen.contains(&error.id) {
                break;
            }
            seen.push(error.id);
            let mut fields = vec![];
            for name in ["message", "file", "line"] {
                let field = self.root_field(&error, name);
                fields.push(self.text_of(&field)?);
            }
            let mut message = fields[0].to_vec();
            let is_type_error = ["TypeError", "ArgumentCountError"].contains(&&*error.class.name);
            if is_type_error && String::from_utf8_lossy(&message).contains(", called in ") {
                message.extend_from_slice(b" and defined");
            }
            let trace = self.root_field(&error, "trace");
            let trace = self.trace_text(&trace)?;
            let mut text = title(&error.class.name).as_bytes().to_vec();
            if !message.is_empty() {
                text.extend_from_slice(b": ");
                text.extend(message);
            }
            text.extend_from_slice(b" in ");
            text.extend_from_slice(&fields[1]);
            text.push(b':');
            text.extend_from_slice(&fields[2]);
            text.extend_from_slice(b"\nStack trace:\n");
            text.extend(trace);
            if !result.is_empty() {
                text.extend_from_slice(b"\n\nNext ");
                text.extend(result);
            }
            result = text;
            current = match self.root_field(&error, "previous") {
                Value::Object(previous) => Some(previous),
                _ => None,
            };
        }

        let text = Value::Text(result.into());
        self.set_root_field(error, "string", text.clone());

        Ok(text)
    }

    fn bind_closure(&mut self, object: &Object, closure: &Closure, this: &Value, scope: &Value) -> Outcome<Value> {
        let keeps_scope = matches!(scope, Value::Text(text) if &**text == b"static");
        let scope = match scope {
            _ if keeps_scope => closure.scope.clone(),
            Value::Null => None,
            Value::Object(object) => Some(object.class.clone()),
            other => {
                let name = self.name_of(other)?;
                match self.find_class(&name, true)? {
                    Some(class) => Some(class),
                    None => {
                        self.warn(format!("Class \"{name}\" not found"))?;

                        return Ok(Value::Null);
                    }
                }
            }
        };
        let this = if let Value::Object(this) = this { Some(this.clone()) } else { None };
        let Target::User(function) = &closure.target else {
            return Err(self.unknown("MethodCall", "a new binding of a closure of a library function"));
        };
        if let Some(message) = refusal(closure, function, this.as_ref(), scope.as_ref()) {
            self.warn(message)?;

            return Ok(Value::Null);
        }
        let scope = match (&this, scope) {
            (Some(_), None) => Some(self.known_class("Closure")?),
            (_, scope) => scope,
        };
        let statics = function.statics.borrow().iter().map(|(name, value)| (name.clone(), cell(value.borrow().clone()))).collect();
        let copy =
            Function { name: function.name.clone(), flags: function.flags, statics: RefCell::new(statics), ..self.function(function.id, scope.as_ref()) };
        let bound = Closure {
            target: Target::User(Rc::new(copy)),
            late: this.as_ref().map(|this| this.class.clone()).or_else(|| scope.clone()),
            this: this.filter(|_| !function.flags.is_static),
            scope,
            captures: closure.captures.clone(),
            is_from_callable: closure.is_from_callable,
        };

        Ok(Value::Object(closure_object(object.class.clone(), bound)))
    }

    fn call_closure(&mut self, object: &Object, closure: &Closure, this: &Value, rest: &Value) -> Outcome<Held> {
        let Value::Object(target) = this else { return Ok(Held::Empty) };
        let bound = self.bind_closure(object, closure, this, &Value::Object(target.clone()))?;
        let Value::Object(bound) = bound else { return Ok(Held::Empty) };
        let Some(closure) = bound.closure() else { return Ok(Held::Empty) };
        let mut arguments = super::frame::Arguments::default();
        if let Value::Array(rest) = rest {
            for (key, slot) in &rest.items {
                match key.value() {
                    Value::Text(name) => arguments.named.push((String::from_utf8_lossy(&name).into(), slot.clone())),
                    _ => arguments.positional.push(Some(slot.clone())),
                }
            }
        }

        self.invoke(Bound::of_closure(&bound, &closure), arguments)
    }

    pub fn closure_fields(closure: &Closure) -> Vec<(Name, Value)> {
        let mut result: Vec<(Name, Value)> = vec![];
        let Target::User(function) = &closure.target else {
            if let Target::Library(name) = &closure.target {
                result.push(("function".into(), Value::from(&**name)));
            }

            return result;
        };
        let signature = &function.signature;
        if closure.is_from_callable {
            result.push(("function".into(), function_title_full(function).into()));
        } else {
            result.push(("name".into(), Value::from(&*function.name)));
            result.push(("file".into(), Value::from(&*signature.path)));
            result.push(("line".into(), Value::Int(signature.line.into())));
        }
        if let Some(this) = &closure.this {
            result.push(("this".into(), Value::Object(this.clone())));
        }
        if !signature.parameters.is_empty() {
            let last = signature.parameters.iter().rposition(|parameter| !parameter.is_optional && !parameter.variadic);
            let mut parameters = Array::default();
            for (position, parameter) in signature.parameters.iter().enumerate() {
                let name = format!("{}${}", if parameter.by_reference { "&" } else { "" }, parameter.name);
                let word = if last.is_some_and(|last| position <= last) { "<required>" } else { "<optional>" };
                parameters.insert(crate::value::Key::text(name.as_bytes()), Slot::Value(word.into()));
            }
            result.push(("parameter".into(), parameters.into()));
        }

        result
    }
}

fn root_position(object: &Object, name: &str) -> Option<usize> {
    let is_root = |property: &object::Property| &*property.name == name && ["Exception", "Error"].contains(&&*property.owner);

    object.class.slots.iter().position(|property| is_root(property)).or_else(|| object.class.properties.get(name).copied())
}

fn function_title_full(function: &Function) -> String {
    function_title(&function.owner, &function.name)
}

fn refusal(closure: &Closure, function: &Function, this: Option<&Object>, scope: Option<&Rc<Class>>) -> Option<String> {
    let is_method = closure.is_from_callable && function.scope.is_some();
    match this {
        Some(_) if function.flags.is_static => return Some("Cannot bind an instance to a static closure".into()),
        Some(this) if is_method && function.scope.is_some_and(|scope| !this.class.is_a(scope)) => {
            let owner = title(function.owner.as_deref().unwrap_or_default());

            return Some(format!("Cannot bind method {owner}::{}() to object of class {}", function.name, title(&this.class.name)));
        }
        None if is_method && !function.flags.is_static => return Some("Cannot unbind $this of method".into()),
        None if !closure.is_from_callable && closure.this.is_some() && function.routine.receiver.is_some() => {
            return Some("Cannot unbind $this of closure using $this".into());
        }
        _ => {}
    }
    let is_same = scope.map(|scope| scope.id) == function.scope;
    if let Some(scope) = scope.filter(|_| !is_same)
        && scope.path().is_none()
        && scope.kind() == ClassKind::Class
    {
        return Some(format!("Cannot bind closure to scope of internal class {}", scope.name));
    }
    if closure.is_from_callable && !is_same {
        let kind = if function.scope.is_some() { "method" } else { "function" };

        return Some(format!("Cannot rebind scope of closure created from {kind}"));
    }

    None
}
