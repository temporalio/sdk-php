use super::Entry;
use super::call::{Call, shown, unknown};
use interpreter::host::{Content, Field, Machine, Stop, Visibility};
use interpreter::value::{Key, Object, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[("print_r(mixed $value, bool $return = false)", print_r)];

const STEP: usize = 4;
const RECURSION: &[u8] = b" *RECURSION*";

fn print_r(call: &mut Call) -> Result<Value, Stop> {
    let mut print = Print { machine: call.machine, open: vec![], text: vec![] };
    print.value(&call.arguments[0].clone().unwrap_or(Value::Null), 0)?;
    let text = print.text;
    if call.flag(1) == Some(true) {
        return Ok(Value::Text(text.into()));
    }
    call.machine.print(&text)?;

    Ok(Value::Bool(true))
}

struct Print<'a> {
    machine: &'a mut dyn Machine,
    open: Vec<*const ()>,
    text: Vec<u8>,
}

impl Print<'_> {
    fn add(&mut self, text: &str) {
        self.text.extend_from_slice(text.as_bytes());
    }

    fn value(&mut self, value: &Value, indent: usize) -> Result<(), Stop> {
        match value {
            Value::Array(array) => {
                self.add("Array\n");
                if !self.open(Rc::as_ptr(array).cast(), indent) {
                    return Ok(());
                }
                for (key, slot) in &array.items {
                    self.item(key, "", &slot.value(), indent)?;
                }
                self.close(indent);
            }
            Value::Object(object) => self.object(object, indent)?,
            Value::Unknown(reason) => return Err(unknown(reason)),
            value => {
                let text = self.machine.text(value)?;
                self.text.extend_from_slice(&text);
            }
        }

        Ok(())
    }

    fn object(&mut self, object: &Object, indent: usize) -> Result<(), Stop> {
        let view = self.machine.object(object)?;
        let backing = view.fields.iter().find(|field| field.name == Key::Text(b"value"[..].into()));
        let kind = match (&view.case, backing) {
            (None, _) => "Object".into(),
            (Some(_), Some(Field { content: Content::Slot(slot), .. })) => format!("Enum:{}", slot.value().kind()),
            (Some(_), _) => "Enum".into(),
        };
        self.add(&format!("{} {kind}\n", shown(&view.class)));
        if !self.open(Rc::as_ptr(object).cast(), indent) {
            return Ok(());
        }
        for Field { name, visibility, content } in &view.fields {
            let suffix = match visibility {
                Visibility::Public => String::new(),
                Visibility::Protected => ":protected".into(),
                Visibility::Private(class) => format!(":{}:private", shown(class)),
            };
            if let Content::Slot(slot) = content {
                self.item(name, &suffix, &slot.value(), indent)?;
            }
        }
        self.close(indent);

        Ok(())
    }

    fn item(&mut self, key: &Key, suffix: &str, value: &Value, indent: usize) -> Result<(), Stop> {
        self.add(&format!("{}[", " ".repeat(indent + STEP)));
        self.text.extend_from_slice(&key.bytes());
        self.add(&format!("{suffix}] => "));
        self.value(value, indent + 2 * STEP)?;
        self.add("\n");

        Ok(())
    }

    fn open(&mut self, place: *const (), indent: usize) -> bool {
        if self.open.contains(&place) {
            self.text.extend_from_slice(RECURSION);
            return false;
        }
        self.open.push(place);
        self.add(&format!("{}(\n", " ".repeat(indent)));

        true
    }

    fn close(&mut self, indent: usize) {
        self.open.pop();
        self.add(&format!("{})\n", " ".repeat(indent)));
    }
}
