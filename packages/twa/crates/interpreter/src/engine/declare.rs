use super::call::is_internal;
use super::object::title;
use super::{Engine, Outcome};
use crate::value::{Name, Value};
use std::rc::Rc;
use twa_ir::graph::FunctionId;
use twa_php::declaration::{ClassDeclaration, Declaration};

impl Engine<'_> {
    pub fn declare(&mut self, declaration: &Declaration, value: Option<Value>) -> Outcome<()> {
        match declaration {
            Declaration::Function(id) => self.declare_function(*id),
            Declaration::EarlyClass(class) => self.declare_early(class),
            Declaration::Class(class) => self.declare_class(class),
            Declaration::Constant(name) => {
                if let Some(Value::Unknown(unknown)) = &value {
                    return Err(self.unknown_value(unknown));
                }
                if !self.define_constant(name, value.unwrap_or(Value::Null)) {
                    self.warn(format!("Constant {name} already defined"))?;
                }

                Ok(())
            }
        }
    }

    fn declare_function(&mut self, id: FunctionId) -> Outcome<()> {
        let function = self.function(id, None);
        let name: Name = function.name.to_ascii_lowercase().into();
        let known = self.functions.get(&name).map(|known| (known.signature.path.clone(), known.signature.line));
        if known.is_none() && !is_internal("function", &name) {
            self.functions.insert(name, Rc::new(function));

            return Ok(());
        }
        let place = known.map_or_else(String::new, |(path, line)| format!(" (previously declared in {path}:{line})"));
        let (path, line) = (function.signature.path.clone(), function.signature.line);

        Err(self.fatal_at(format!("Cannot redeclare function {}(){place}", function.name), &path, line))
    }

    fn declare_early(&mut self, class: &Rc<ClassDeclaration>) -> Outcome<()> {
        let name = class.name.to_ascii_lowercase();
        let is_ready = match &class.parent {
            Some(parent) => self.classes.contains_key(&*parent.to_ascii_lowercase()),
            None => true,
        };
        if !is_ready || self.classes.contains_key(&*name) || is_internal("class", &name) {
            return Ok(());
        }
        self.is_early = true;
        let result = self.link(class);
        self.is_early = false;
        if std::mem::take(&mut self.is_postponed) {
            return Ok(());
        }
        self.early.push(Rc::as_ptr(class));

        result
    }

    fn declare_class(&mut self, class: &Rc<ClassDeclaration>) -> Outcome<()> {
        let pointer = Rc::as_ptr(class);
        if let Some(position) = self.early.iter().position(|early| *early == pointer) {
            self.early.remove(position);

            return Ok(());
        }
        let name = class.name.to_ascii_lowercase();
        if class.is_anonymous && self.classes.contains_key(&*name) {
            return Ok(());
        }
        if self.linking.contains(&name.as_str().into()) {
            return Err(self.unknown("Class", "a class declared during its own declaration"));
        }
        if let Some(known) = self.classes.get(&*name) {
            let place = known.path().map_or_else(String::new, |path| format!(" (previously declared in {path}:{})", known.linked.declaration.line));
            let word = super::check::kind_word(known.kind());
            let message = format!("Cannot redeclare {word} {}{place}", title(&known.name));

            return Err(self.fatal_at(message, &class.path, class.line));
        }
        if !class.path.is_empty() && is_internal("class", &name) {
            return Err(self.unknown("Class", format!("a declaration of the class {} of PHP", class.name)));
        }

        self.link(class)
    }

    pub fn define_constant(&mut self, name: &str, value: Value) -> bool {
        if self.find_constant(name).is_some() {
            return false;
        }
        let key = match name.rsplit_once('\\') {
            Some((folder, last)) => format!("{}\\{last}", folder.to_ascii_lowercase()),
            None => name.into(),
        };
        self.constants.insert(key.into(), value);

        true
    }
}
