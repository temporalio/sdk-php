use super::frame::Activation;
use super::object::{Field, title};
use super::{Engine, Outcome};
use crate::host::{Level, Stop};
use crate::number::echo_text;
use crate::value::{Array, Bytes, Key, Name, Object, Slot, Unknown, Value};

use std::rc::Rc;

const EXCEPTION_TEXT_LIMIT: usize = 15;
pub const ALWAYS_REPORTED: i64 = 4437;

impl Level {
    pub fn number(self) -> i64 {
        match self {
            Self::Warning => 2,
            Self::Notice => 8,
            Self::Deprecated => 8192,
        }
    }
}

fn word(level: i64) -> &'static str {
    match level {
        2 | 512 => "Warning",
        8 | 1024 => "Notice",
        8192 | 16384 => "Deprecated",
        4096 => "Recoverable fatal error",
        _ => "Fatal error",
    }
}

impl Engine<'_> {
    pub fn warn(&mut self, message: impl Into<String>) -> Outcome<()> {
        self.report(Level::Warning.number(), &message.into())
    }

    pub fn deprecate(&mut self, message: impl Into<String>) -> Outcome<()> {
        self.report(Level::Deprecated.number(), &message.into())
    }

    pub fn restore(&mut self, level: i64) {
        if (self.reporting & !ALWAYS_REPORTED) == 0 {
            self.reporting = level;
        }
    }

    pub fn note(&mut self, message: impl Into<String>) -> Outcome<()> {
        self.report(Level::Notice.number(), &message.into())
    }

    pub fn place(&self) -> (Name, u32) {
        let user = self.stack.iter().rev().find_map(|activation| activation.path.clone().map(|path| (path, activation.line.get())));

        user.unwrap_or_else(|| ("Unknown".into(), 0))
    }

    pub fn has_error_handler(&self) -> bool {
        self.error_handlers.iter().any(|(handler, _)| handler.is_some())
    }

    pub fn report(&mut self, level: i64, message: &str) -> Outcome<()> {
        let (path, line) = self.place();

        self.report_at(level, message, &path, line)
    }

    pub fn report_at(&mut self, level: i64, message: &str, path: &Name, line: u32) -> Outcome<()> {
        if let Some((Some(handler), levels)) = self.error_handlers.last().cloned()
            && levels & level != 0
        {
            let is_changing = std::mem::take(&mut self.is_changing);
            self.error_handlers.push((None, 0));
            let depth = self.error_handlers.len();
            let arguments = [Value::Int(level), message.to_owned().into(), Value::from(&**path), Value::Int(line.into())];
            let result = self.call_value(&handler, arguments.to_vec().into());
            if self.error_handlers.len() >= depth && matches!(self.error_handlers[depth - 1], (None, 0)) {
                self.error_handlers.remove(depth - 1);
            }
            let result = result?;
            if is_changing && self.callable(&handler)?.function().is_none_or(|function| function.reaches_outside()) {
                return Err(self.unknown("Assignment", "a call of an error handler during a change"));
            }
            if !matches!(result, Value::Bool(false)) {
                return Ok(());
            }
        }
        if self.reporting & level != 0 {
            self.show(word(level), message.as_bytes(), path, line)?;
        }
        if level == 256 {
            return Err(Stop::Fatal);
        }

        Ok(())
    }

    pub fn show(&mut self, word: &str, message: &[u8], path: &Name, line: u32) -> Outcome<()> {
        self.write(format!("\n{word}: ").as_bytes())?;
        self.write(message)?;

        self.write(format!(" in {path} on line {line}\n").as_bytes())
    }

    pub fn fatal_at(&mut self, message: impl Into<String>, path: &Name, line: u32) -> Stop {
        self.show("Fatal error", message.into().as_bytes(), path, line).err().unwrap_or(Stop::Fatal)
    }

    pub fn parse_error(&mut self, message: &str, path: &Name, line: u32) -> Stop {
        match self.error_object("ParseError", message) {
            Ok(error) => {
                self.set_field(&error, "file", Value::from(&**path));
                self.set_field(&error, "line", Value::Int(line.into()));

                Stop::Thrown(Value::Object(error))
            }
            Err(stop) => stop,
        }
    }

    pub fn unknown(&mut self, kind: &str, reason: impl Into<String>) -> Stop {
        let (_, line) = self.place();
        let unknown = Unknown { line, kind: kind.into(), reason: reason.into() };

        self.unknown_value(&unknown)
    }

    pub fn unknown_value(&mut self, unknown: &Unknown) -> Stop {
        self.unknown.get_or_insert_with(|| unknown.clone());

        Stop::Unknown(unknown.reason.clone())
    }

    pub fn silence(&mut self) -> i64 {
        let level = self.reporting;
        self.reporting &= ALWAYS_REPORTED;

        level
    }

    pub fn throw(&mut self, class: &str, message: impl Into<String>) -> Stop {
        match self.error_object(class, &message.into()) {
            Ok(error) => Stop::Thrown(Value::Object(error)),
            Err(stop) => stop,
        }
    }

    pub fn error(&mut self, message: impl Into<String>) -> Stop {
        self.throw("Error", message)
    }

    pub fn type_error(&mut self, message: impl Into<String>) -> Stop {
        self.throw("TypeError", message)
    }

    fn error_object(&mut self, class: &str, message: &str) -> Outcome<Object> {
        let Some(class) = self.find_class(class, false)? else {
            return Err(self.unknown("Class", format!("the class {class} of an error")));
        };
        let object = self.instantiate(&class)?;
        self.set_field(&object, "message", message.to_owned().into());

        Ok(object)
    }

    pub fn field(&self, object: &Object, name: &str) -> Value {
        let slot = object.class.slots.iter().rposition(|property| &*property.name == name);
        match slot.map(|slot| object.fields.borrow()[slot].clone()) {
            Some(Field::Set(slot)) => slot.value(),
            _ => Value::Null,
        }
    }

    pub fn set_field(&self, object: &Object, name: &str, value: Value) {
        if let Some(slot) = object.class.slots.iter().position(|property| &*property.name == name) {
            object.fields.borrow_mut()[slot] = Field::Set(Slot::Value(value));
        }
    }

    fn is_below_constant(&self) -> bool {
        let Some(position) = self.stack.iter().position(|activation| activation.is_hidden && activation.name.is_none()) else { return false };
        let place_of = |activation: &Rc<Activation>| activation.path.clone().map(|path| (path, activation.line.get()));

        self.stack[..position].iter().rev().find_map(place_of).is_some_and(|place| place != self.place())
    }

    pub fn meet_value(&self, reason: &str) -> Value {
        Value::Unknown(Rc::new(Unknown { line: self.place().1, kind: "Call".into(), reason: reason.into() }))
    }

    pub fn trace(&self) -> Value {
        if self.is_below_constant() {
            return self.meet_value("a trace inside a constant expression");
        }
        let mut result = Array::default();
        let stack: Vec<_> = self.stack.iter().filter(|activation| !activation.is_hidden).cloned().collect();
        for position in (1..stack.len()).rev() {
            let (activation, caller) = (&stack[position], &stack[position - 1]);
            let mut entry = Array::default();
            let mut put = |key: &str, value: Value| entry.insert(Key::text(key.as_bytes()), Slot::Value(value));
            if let Some(path) = &caller.path {
                put("file", Value::from(&**path));
                put("line", Value::Int(caller.line.get().into()));
            }
            put("function", activation.name.as_deref().unwrap_or("eval").into());
            if let Some(owner) = &activation.scope
                && activation.name.is_some()
                && activation.function.as_ref().is_some_and(|function| function.scope.is_some())
            {
                let owner = activation.function.as_ref().and_then(|function| function.owner.clone()).unwrap_or_else(|| owner.name.clone());
                put("class", Value::from(&*owner));
                put("type", if activation.this.is_some() { "->" } else { "::" }.into());
            }
            if activation.name.is_some() {
                put("args", Self::trace_arguments(activation).into());
            }
            result.push(Slot::Value(entry.into()));
        }

        result.into()
    }

    pub fn present_arguments(activation: &Activation) -> Vec<Value> {
        let routine = activation.function.as_ref().map(|function| &function.routine);
        let parameters = routine.map_or(&[][..], |routine| &routine.parameters);
        let variables = activation.variables.borrow();
        let present = |(position, argument): (usize, &Slot)| {
            let parameter = parameters.get(position).filter(|parameter| !parameter.is_variadic);
            let current = parameter.zip(routine).and_then(|(parameter, routine)| variables.cells.get(&routine.slots[parameter.slot])?.as_ref());

            current.map_or_else(|| argument.value(), |cell| cell.borrow().clone())
        };

        activation.arguments.borrow().iter().enumerate().map(present).collect()
    }

    fn trace_arguments(activation: &Activation) -> Array {
        let mut result = Array::default();
        for value in Self::present_arguments(activation) {
            result.push(Slot::Value(value));
        }
        for (name, slot) in &activation.named {
            result.insert(Key::text(name.as_bytes()), Slot::Value(slot.value()));
        }

        result
    }

    pub fn trace_text(&mut self, trace: &Value) -> Outcome<Vec<u8>> {
        let trace = match trace {
            Value::Array(trace) => trace,
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
            _ => return Ok(vec![]),
        };
        let mut result = vec![];
        for (position, entry) in trace.items.values().enumerate() {
            let Value::Array(entry) = entry.value() else { continue };
            let text = |key: &str| match entry.get(&Key::text(key.as_bytes())) {
                Some(Value::Text(text)) => text,
                _ => Bytes::from(&b""[..]),
            };
            result.extend(format!("#{position} ").bytes());
            match entry.get(&Key::text(b"file")) {
                Some(Value::Text(file)) => {
                    let line = entry.get(&Key::text(b"line"));
                    result.extend_from_slice(&file);
                    result.extend(format!("({}): ", if let Some(Value::Int(line)) = line { line } else { 0 }).bytes());
                }
                _ => result.extend_from_slice(b"[internal function]: "),
            }
            for part in ["class", "type", "function"] {
                result.extend_from_slice(title_bytes(&text(part)));
            }
            result.push(b'(');
            if let Some(Value::Array(arguments)) = entry.get(&Key::text(b"args")) {
                for (position, (key, argument)) in arguments.items.iter().enumerate() {
                    if position > 0 {
                        result.extend_from_slice(b", ");
                    }
                    if let Key::Text(name) = key {
                        result.extend_from_slice(name);
                        result.extend_from_slice(b": ");
                    }
                    let argument = argument.value();
                    if let Value::Unknown(unknown) = &argument {
                        return Err(self.unknown_value(unknown));
                    }
                    result.extend(self.short_text(&argument));
                }
            }
            result.extend_from_slice(b")\n");
        }
        result.extend(format!("#{} {{main}}", trace.items.len()).bytes());

        Ok(result)
    }

    pub fn short_text(&self, value: &Value) -> Vec<u8> {
        match value {
            Value::Null => b"NULL".to_vec(),
            Value::Bool(value) => value.to_string().into_bytes(),
            Value::Int(number) => number.to_string().into_bytes(),
            Value::Float(number) => echo_text(*number).into_bytes(),
            Value::Text(text) => {
                let mut result = vec![b'\''];
                result.extend(escaped(&text[..text.len().min(EXCEPTION_TEXT_LIMIT)]));
                result.extend_from_slice(if text.len() > EXCEPTION_TEXT_LIMIT { b"...'" } else { b"'" });

                result
            }
            Value::Array(_) => b"Array".to_vec(),
            Value::Object(object) => match self.case_name(object) {
                Some(case) => format!("{}::{case}", object.class.name).into_bytes(),
                None => format!("Object({})", title(&object.class.name)).into_bytes(),
            },
            Value::Unknown(_) => b"...".to_vec(),
        }
    }

    pub fn uncaught(&mut self, error: &Value) -> Outcome<()> {
        let Value::Object(object) = error else { return Ok(()) };
        let (path, line) = (self.field(object, "file"), self.field(object, "line"));
        let text = match self.call_method(object, "__tostring", vec![]) {
            Ok(Value::Text(text)) => text,
            Ok(_) | Err(Stop::Thrown(_)) => return Err(self.unknown("Throw", "an exception without a text")),
            Err(stop) => return Err(stop),
        };
        let (Value::Text(path), Value::Int(line)) = (path, line) else { return Ok(()) };
        let is_exact = |name: &str| object.class.name.eq_ignore_ascii_case(name);
        if is_exact("ParseError") || is_exact("CompileError") {
            let word = if is_exact("ParseError") { "Parse error" } else { "Fatal error" };
            let message = self.field(object, "message");
            let message = self.text_of(&message)?;

            return self.show(word, &message, &String::from_utf8_lossy(&path).into(), line as u32);
        }
        let message = [&b"Uncaught "[..], &text, b"\n  thrown"].concat();
        let path = if path.is_empty() { "Unknown".into() } else { String::from_utf8_lossy(&path) };

        self.show("Fatal error", &message, &path.into(), line as u32)
    }
}

fn title_bytes(name: &[u8]) -> &[u8] {
    name.split(|byte| *byte == 0).next().unwrap_or(name)
}

fn escaped(text: &[u8]) -> Vec<u8> {
    let mut result = vec![];
    for byte in text {
        match byte {
            b'\n' => result.extend_from_slice(b"\\n"),
            b'\r' => result.extend_from_slice(b"\\r"),
            b'\t' => result.extend_from_slice(b"\\t"),
            0x0c => result.extend_from_slice(b"\\f"),
            0x0b => result.extend_from_slice(b"\\v"),
            0x1b => result.extend_from_slice(b"\\e"),
            b'\\' => result.extend_from_slice(b"\\\\"),
            32..=126 => result.push(*byte),
            _ => result.extend(format!("\\x{byte:02X}").bytes()),
        }
    }

    result
}
