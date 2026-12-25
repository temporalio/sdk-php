use super::Entry;
use super::call::{Call, shown, unknown};
use interpreter::host::{Content, Field, Machine, Stop, Visibility};
use interpreter::number::exact_text;
use interpreter::value::{Key, Object, Slot, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[("var_dump(mixed $value, mixed ...$values)", var_dump)];

fn var_dump(call: &mut Call) -> Result<Value, Stop> {
    for value in call.rest(0) {
        Dump { machine: call.machine, open: vec![] }.value(&value, "", 0)?;
    }

    Ok(Value::Null)
}

struct Dump<'a> {
    machine: &'a mut dyn Machine,
    open: Vec<*const ()>,
}

impl Dump<'_> {
    fn print(&mut self, text: &str) -> Result<(), Stop> {
        self.machine.print(text.as_bytes())
    }

    fn slot(&mut self, slot: &Slot, indent: usize) -> Result<(), Stop> {
        self.value(&slot.value(), if slot.is_reference() { "&" } else { "" }, indent)
    }

    fn value(&mut self, value: &Value, mark: &str, indent: usize) -> Result<(), Stop> {
        let spaces = " ".repeat(indent);
        match value {
            Value::Null => self.print(&format!("{spaces}{mark}NULL\n")),
            Value::Bool(flag) => self.print(&format!("{spaces}{mark}bool({flag})\n")),
            Value::Int(number) => self.print(&format!("{spaces}{mark}int({number})\n")),
            Value::Float(number) => self.print(&format!("{spaces}{mark}float({})\n", exact_text(*number))),
            Value::Text(text) => {
                self.print(&format!("{spaces}{mark}string({}) \"", text.len()))?;
                self.machine.print(text)?;
                self.print("\"\n")
            }
            Value::Array(array) => {
                if !self.enter(Rc::as_ptr(array).cast(), &spaces)? {
                    return Ok(());
                }
                self.print(&format!("{spaces}{mark}array({}) {{\n", array.items.len()))?;
                for (key, slot) in &array.items {
                    self.key(key, &spaces, "")?;
                    self.slot(slot, indent + 2)?;
                }
                self.leave(&spaces)
            }
            Value::Object(object) => self.object(object, mark, indent),
            Value::Unknown(reason) => Err(unknown(reason)),
        }
    }

    fn object(&mut self, object: &Object, mark: &str, indent: usize) -> Result<(), Stop> {
        let spaces = " ".repeat(indent);
        let place = Rc::as_ptr(object).cast();
        if self.open.contains(&place) {
            return self.print(&format!("{spaces}*RECURSION*\n"));
        }
        let view = self.machine.object(object)?;
        if let Some(case) = view.case {
            return self.print(&format!("{spaces}{mark}enum({}::{case})\n", shown(&view.class)));
        }
        self.enter(place, &spaces)?;
        let count = view.fields.iter().filter(|field| matches!(field.content, Content::Slot(_))).count();
        self.print(&format!("{spaces}{mark}object({})#{} ({count}) {{\n", shown(&view.class), view.handle))?;
        for Field { name, visibility, content } in &view.fields {
            let suffix = match visibility {
                Visibility::Public => String::new(),
                Visibility::Protected => ":protected".into(),
                Visibility::Private(class) => format!(":\"{}\":private", shown(class)),
            };
            self.key(name, &spaces, &suffix)?;
            match content {
                Content::Slot(slot) => self.slot(slot, indent + 2)?,
                Content::Virtual => {}
                Content::Uninitialized(kind) => self.print(&format!("{spaces}  uninitialized({kind})\n"))?,
            }
        }

        self.leave(&spaces)
    }

    fn key(&mut self, key: &Key, spaces: &str, suffix: &str) -> Result<(), Stop> {
        match key {
            Key::Int(number) => self.print(&format!("{spaces}  [{number}]=>\n")),
            Key::Text(text) => {
                self.print(&format!("{spaces}  [\""))?;
                self.machine.print(text)?;
                self.print(&format!("\"{suffix}]=>\n"))
            }
        }
    }

    fn enter(&mut self, place: *const (), spaces: &str) -> Result<bool, Stop> {
        if self.open.contains(&place) {
            self.print(&format!("{spaces}*RECURSION*\n"))?;
            return Ok(false);
        }
        self.open.push(place);

        Ok(true)
    }

    fn leave(&mut self, spaces: &str) -> Result<(), Stop> {
        self.open.pop();
        self.print(&format!("{spaces}}}\n"))
    }
}
