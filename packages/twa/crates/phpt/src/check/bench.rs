use crate::library::Shelf;
use interpreter::host::{Class, Field, Frame, Handler, Level, Library, Machine, Method, Stop, View};
use interpreter::number::echo_text;
use interpreter::value::{Bytes, Name, Object, Slot, Value};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Bench {
    shelf: Rc<Shelf>,
    is_strict: bool,
    pub keeps_strict: bool,
    printed: Vec<u8>,
    constants: HashMap<String, Value>,
    reporting: i64,
}

impl Bench {
    pub fn new(shelf: Shelf, is_strict: bool) -> Self {
        Self { shelf: Rc::new(shelf), is_strict, keeps_strict: false, printed: vec![], constants: HashMap::new(), reporting: 32767 }
    }

    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.printed)
    }

    pub fn show(&mut self, value: &Value) {
        if let Value::Text(text) = value {
            self.printed.extend_from_slice(text);
            self.printed.push(b'\n');
        }
    }

    pub fn run(&mut self, name: &str, arguments: &mut Vec<Option<Value>>) -> Result<Value, Stop> {
        let shelf = self.shelf.clone();
        let function = shelf.function(&name.to_ascii_lowercase()).ok_or_else(|| absent(name))?;

        (function.body)(self, arguments)
    }

    pub fn echo(&mut self, value: &Value) -> Result<Value, Stop> {
        let text = self.text(value)?;
        self.print(&text)?;

        Ok(Value::Null)
    }
}

fn absent(name: &str) -> Stop {
    Stop::Unknown(format!("the bench has no {name}"))
}

impl Machine for Bench {
    fn print(&mut self, text: &[u8]) -> Result<(), Stop> {
        self.printed.extend_from_slice(text);

        Ok(())
    }

    fn notice(&mut self, level: Level, message: &str) -> Result<(), Stop> {
        let level = match level {
            Level::Warning => 2,
            Level::Notice => 8,
            _ => 8192,
        };

        self.trigger(level, message)
    }

    fn raise(&mut self, class: &str, message: &str) -> Stop {
        Stop::Thrown(Value::from(format!("{class}: {message}")))
    }

    fn call(&mut self, callee: &Value, arguments: Vec<(Option<Name>, Slot)>) -> Result<Value, Stop> {
        let Value::Text(name) = callee else { return Err(absent("such callback")) };
        if arguments.iter().any(|(name, _)| name.is_some()) {
            return Err(absent("named arguments"));
        }
        let is_strict = self.is_strict;
        self.is_strict &= self.keeps_strict;
        let name = String::from_utf8_lossy(name).into_owned();
        let result = self.run(&name, &mut arguments.into_iter().map(|(_, slot)| Some(slot.value())).collect());
        self.is_strict = is_strict;

        result
    }

    fn text(&mut self, value: &Value) -> Result<Bytes, Stop> {
        Ok(match value {
            Value::Null | Value::Bool(false) => Bytes::from([]),
            Value::Bool(true) => Bytes::from(*b"1"),
            Value::Int(number) => number.to_string().into_bytes().into(),
            Value::Float(number) => echo_text(*number).into_bytes().into(),
            Value::Text(text) => text.clone(),
            Value::Array(_) => {
                self.notice(Level::Warning, "Array to string conversion")?;
                Bytes::from(*b"Array")
            }
            Value::Object(_) | Value::Unknown(_) => return Err(absent("text of an object")),
        })
    }

    fn is_callable(&mut self, value: &Value) -> Result<bool, Stop> {
        let Value::Text(name) = value else { return Ok(false) };

        Ok(self.has_function(&String::from_utf8_lossy(name)))
    }

    fn compare(&mut self, _: &Value, _: &Value, _: bool) -> Result<bool, Stop> {
        Err(absent("compare"))
    }

    fn order(&mut self, _: &Value, _: &Value) -> Result<i64, Stop> {
        Err(absent("order"))
    }

    fn is_strict(&self) -> bool {
        self.is_strict
    }

    fn object(&mut self, _: &Object) -> Result<View, Stop> {
        Err(absent("object"))
    }

    fn class(&mut self, _: &str, _: bool) -> Result<Option<Class>, Stop> {
        Ok(None)
    }

    fn is_a(&mut self, _: &str, _: &str) -> Result<bool, Stop> {
        Ok(false)
    }

    fn methods(&mut self, _: &str) -> Result<Vec<Method>, Stop> {
        Err(absent("methods"))
    }

    fn properties(&mut self, _: &str) -> Result<Vec<Field>, Stop> {
        Err(absent("properties"))
    }

    fn alias(&mut self, _: &str, _: &str) -> Result<bool, Stop> {
        Err(absent("alias"))
    }

    fn has_function(&self, name: &str) -> bool {
        self.shelf.function(&name.to_ascii_lowercase()).is_some()
    }

    fn constant(&mut self, name: &str) -> Result<Option<Value>, Stop> {
        Ok(self.constants.get(name).cloned())
    }

    fn define(&mut self, name: &str, value: Value) -> Result<bool, Stop> {
        if self.constants.contains_key(name) {
            return Ok(false);
        }
        self.constants.insert(name.into(), value);

        Ok(true)
    }

    fn frames(&self) -> Vec<Frame> {
        vec![]
    }

    fn variables(&mut self) -> Result<Vec<(Name, Slot)>, Stop> {
        Err(absent("variables"))
    }

    fn trigger(&mut self, level: i64, message: &str) -> Result<(), Stop> {
        self.print(format!("[{level}] {message}\n").as_bytes())
    }

    fn reporting(&mut self, level: Option<i64>) -> i64 {
        let old = self.reporting;
        self.reporting = level.unwrap_or(old);

        old
    }

    fn set_handler(&mut self, _: Handler, _: Option<Value>, _: i64) -> Result<Value, Stop> {
        Err(absent("handlers"))
    }

    fn restore_handler(&mut self, _: Handler) {}

    fn add_loader(&mut self, _: Value, _: bool) -> Result<(), Stop> {
        Err(absent("loaders"))
    }

    fn collect_cycles(&mut self) -> Result<i64, Stop> {
        Ok(0)
    }
}
