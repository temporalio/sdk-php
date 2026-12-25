use super::Entry;
use super::call::{Call, real_fields, unknown};
use interpreter::host::{Content, Level, Machine, Stop};
use interpreter::number::exact_text;
use interpreter::value::{Key, Object, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[("var_export(mixed $value, bool $return = false)", var_export)];

fn var_export(call: &mut Call) -> Result<Value, Stop> {
    let mut export = Export { machine: call.machine, open: vec![], text: vec![] };
    export.value(&call.arguments[0].clone().unwrap_or(Value::Null), 0)?;
    let text = export.text;
    if call.flag(1) == Some(true) {
        return Ok(Value::Text(text.into()));
    }
    call.machine.print(&text)?;

    Ok(Value::Null)
}

struct Export<'a> {
    machine: &'a mut dyn Machine,
    open: Vec<*const ()>,
    text: Vec<u8>,
}

impl Export<'_> {
    fn add(&mut self, text: &str) {
        self.text.extend_from_slice(text.as_bytes());
    }

    fn value(&mut self, value: &Value, indent: usize) -> Result<(), Stop> {
        match value {
            Value::Null => self.add("NULL"),
            Value::Bool(flag) => self.add(&flag.to_string()),
            Value::Int(i64::MIN) => self.add("-9223372036854775807-1"),
            Value::Int(number) => self.add(&number.to_string()),
            Value::Float(number) => self.add(&with_fraction(*number, &exact_text(*number))),
            Value::Text(text) => self.quoted(text, true),
            Value::Array(array) => {
                if !self.open(Rc::as_ptr(array).cast(), indent)? {
                    return Ok(());
                }
                self.add("array (\n");
                for (key, slot) in &array.items {
                    self.item(key, &slot.value(), indent, 2, true)?;
                }
                self.close(indent, ")");
            }
            Value::Object(object) => self.object(object, indent)?,
            Value::Unknown(reason) => return Err(unknown(reason)),
        }

        Ok(())
    }

    fn object(&mut self, object: &Object, indent: usize) -> Result<(), Stop> {
        if !self.open(Rc::as_ptr(object).cast(), indent)? {
            return Ok(());
        }
        let view = self.machine.object(object)?;
        if let Some(case) = view.case {
            self.open.pop();
            self.add(&format!("\\{}::{case}", view.class));
            return Ok(());
        }
        let is_plain = &*view.class == "stdClass";
        self.add(&if is_plain { "(object) array(\n".into() } else { format!("\\{}::__set_state(array(\n", view.class) });
        for field in &real_fields(view) {
            if let Content::Slot(slot) = &field.content {
                self.item(&field.name, &slot.value(), indent, 3, false)?;
            }
        }
        self.close(indent, if is_plain { ")" } else { "))" });

        Ok(())
    }

    fn item(&mut self, key: &Key, value: &Value, indent: usize, step: usize, marks_zero: bool) -> Result<(), Stop> {
        self.add(&" ".repeat(indent + step));
        match key {
            Key::Int(number) => self.add(&number.to_string()),
            Key::Text(text) => self.quoted(text, marks_zero),
        }
        self.add(" => ");
        self.value(value, indent + 2)?;
        self.add(",\n");

        Ok(())
    }

    fn quoted(&mut self, text: &[u8], marks_zero: bool) {
        self.add("'");
        for byte in text {
            match byte {
                b'\'' | b'\\' => self.text.extend_from_slice(&[b'\\', *byte]),
                0 if marks_zero => self.add("' . \"\\0\" . '"),
                byte => self.text.push(*byte),
            }
        }
        self.add("'");
    }

    fn open(&mut self, place: *const (), indent: usize) -> Result<bool, Stop> {
        if self.open.contains(&place) {
            self.add("NULL");
            self.machine.notice(Level::Warning, "var_export does not handle circular references")?;
            return Ok(false);
        }
        self.open.push(place);
        if indent > 0 {
            self.add(&format!("\n{}", " ".repeat(indent)));
        }

        Ok(true)
    }

    fn close(&mut self, indent: usize, end: &str) {
        self.open.pop();
        self.add(&format!("{}{end}", " ".repeat(indent)));
    }
}

pub fn with_fraction(number: f64, text: &str) -> String {
    if number.is_finite() && !text.contains('.') { format!("{text}.0") } else { text.into() }
}
