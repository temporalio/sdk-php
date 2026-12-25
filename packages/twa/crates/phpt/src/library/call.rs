use interpreter::host::{Field, Level, Machine, Parameter, Stop, View};
use interpreter::value::{Array, Bytes, Value};
use std::rc::Rc;

pub struct Call<'a> {
    pub machine: &'a mut dyn Machine,
    pub name: &'static str,
    pub parameters: &'a [Parameter],
    pub arguments: &'a mut Vec<Option<Value>>,
}

impl Call<'_> {
    pub fn is_given(&self, index: usize) -> bool {
        self.arguments.get(index).is_some_and(Option::is_some)
    }

    pub fn value(&self, index: usize) -> Value {
        self.arguments.get(index).cloned().flatten().unwrap_or(Value::Null)
    }

    pub fn int(&self, index: usize) -> Option<i64> {
        match self.arguments.get(index) {
            Some(Some(Value::Int(number))) => Some(*number),
            _ => None,
        }
    }

    pub fn flag(&self, index: usize) -> Option<bool> {
        match self.arguments.get(index) {
            Some(Some(Value::Bool(flag))) => Some(*flag),
            _ => None,
        }
    }

    pub fn bytes(&self, index: usize) -> Bytes {
        match self.arguments.get(index) {
            Some(Some(Value::Text(text))) => text.clone(),
            _ => Bytes::from([]),
        }
    }

    pub fn string(&self, index: usize) -> String {
        String::from_utf8_lossy(&self.bytes(index)).into_owned()
    }

    pub fn array(&self, index: usize) -> Rc<Array> {
        match self.arguments.get(index) {
            Some(Some(Value::Array(array))) => array.clone(),
            _ => Rc::default(),
        }
    }

    pub fn change<T>(&mut self, index: usize, change: impl FnOnce(&mut Array) -> T) -> T {
        let Some(Some(Value::Array(array))) = self.arguments.get_mut(index) else { unreachable!("the type of the argument is checked") };

        change(Rc::make_mut(array))
    }

    pub fn rest(&self, index: usize) -> Vec<Value> {
        self.arguments.iter().skip(index).flatten().cloned().collect()
    }

    pub fn notice(&mut self, level: Level, message: &str) -> Result<(), Stop> {
        self.machine.notice(level, &format!("{}(): {message}", self.name))
    }

    pub fn argument(&self, index: usize) -> String {
        let place = index.min(self.parameters.len() - 1);
        let name = if self.parameters[place].is_variadic { String::new() } else { format!(" (${})", self.parameters[place].name) };

        format!("Argument #{}{name}", index + 1)
    }

    pub fn argument_error(&mut self, class: &str, index: usize, message: &str) -> Stop {
        let message = format!("{}(): {} {message}", self.name, self.argument(index));

        self.machine.raise(class, &message)
    }

    pub fn value_error(&mut self, index: usize, message: &str) -> Stop {
        self.argument_error("ValueError", index, message)
    }
}

pub fn given(value: &Value) -> String {
    match value {
        Value::Bool(flag) => flag.to_string(),
        value => value.type_name().to_string(),
    }
}

pub fn unknown(value: &interpreter::value::Unknown) -> Stop {
    Stop::Unknown(value.reason.clone())
}

pub fn real_fields(view: View) -> Vec<Field> {
    if ["Closure", "Generator"].contains(&&*view.class) { vec![] } else { view.fields }
}

pub fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn shown(name: &str) -> &str {
    name.split('\0').next().unwrap_or_default()
}
