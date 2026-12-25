use super::call::is_internal;
use super::frame::{Frame, Held};
use super::object::{Class, ClassConstant, Constant, Field, Inner, Instance, Object, Property, title};
use super::property::word;
use super::{Engine, Outcome};
use crate::value::{Name, Slot, Value};
use std::rc::Rc;
use twa_ir::graph::Operand;
use twa_php::declaration::{ClassKind, Type, Visibility};
use twa_php::late::ClassReference;
use twa_php::rows::Relative;

impl Engine<'_> {
    pub fn find_class(&mut self, name: &str, loads: bool) -> Outcome<Option<Rc<Class>>> {
        let name = name.strip_prefix('\\').unwrap_or(name);
        let lower: Name = name.to_ascii_lowercase().into();
        if let Some(class) = self.classes.get(&lower) {
            return Ok(Some(class.clone()));
        }
        if is_internal("class", &lower) {
            return Err(self.unknown("Class", format!("the class {name} of PHP")));
        }
        if loads && self.linking.contains(&lower) {
            return Err(self.unknown("Class", format!("the class {name} during its own declaration")));
        }
        let is_name = !lower.is_empty() && lower.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte >= 0x80 || matches!(byte, b'_' | b'\\'));
        if !loads || !is_name || !self.loading.insert(lower.clone()) {
            return Ok(None);
        }
        let mut result = Ok(None);
        for loader in self.loaders.clone() {
            if let Err(stop) = self.invoke(loader, vec![Value::from(name)].into()) {
                result = Err(stop);
                break;
            }
            if let Some(class) = self.classes.get(&lower) {
                result = Ok(Some(class.clone()));
                break;
            }
        }
        self.loading.remove(&lower);

        result
    }

    pub fn required_class(&mut self, name: &str) -> Outcome<Rc<Class>> {
        match self.find_class(name, true)? {
            Some(class) => Ok(class),
            None => {
                let name = name.strip_prefix('\\').unwrap_or(name).to_owned();

                Err(self.error(format!("Class \"{name}\" not found")))
            }
        }
    }

    pub fn class_of(&mut self, frame: &Frame, reference: &ClassReference) -> Outcome<Rc<Class>> {
        match reference {
            ClassReference::Named(name) => self.required_class(name),
            ClassReference::Relative(relative) => self.relative_class(frame, *relative),
            ClassReference::Value(operand) => match self.operand(frame, operand)? {
                Value::Object(object) => Ok(object.class.clone()),
                Value::Text(text) => self.required_class(&String::from_utf8_lossy(&text)),
                Value::Unknown(unknown) => Err(self.unknown_value(&unknown)),
                _ => Err(self.error("Class name must be a valid object or a string")),
            },
        }
    }

    fn relative_class(&mut self, frame: &Frame, relative: Relative) -> Outcome<Rc<Class>> {
        let activation = &frame.activation;
        let Some(scope) = activation.scope.clone() else {
            return Err(self.error(format!("Cannot access \"{}\" when no class scope is active", relative.name())));
        };
        match relative {
            Relative::Scope => Ok(scope),
            Relative::Late => Ok(activation.late.clone().unwrap_or(scope)),
            Relative::Parent => match &scope.parent {
                Some(parent) => Ok(parent.clone()),
                None => Err(self.error("Cannot access \"parent\" when current class scope has no parent")),
            },
        }
    }

    pub fn instance_of(&mut self, frame: &Frame, value: &Operand, classes: &[ClassReference]) -> Outcome<Held> {
        let value = self.operand(frame, value)?;
        if let Value::Unknown(unknown) = &value {
            return Err(self.unknown_value(unknown));
        }
        for class in classes {
            let class = match class {
                ClassReference::Named(name) => match (&value, self.classes.get(&*name.to_ascii_lowercase())) {
                    (Value::Object(_), Some(class)) => Some(class.clone()),
                    _ => None,
                },
                ClassReference::Relative(relative) => Some(self.relative_class(frame, *relative)?),
                ClassReference::Value(operand) => match self.operand(frame, operand)? {
                    Value::Object(object) => Some(object.class.clone()),
                    Value::Text(text) => self.classes.get(&*String::from_utf8_lossy(&text).to_ascii_lowercase()).cloned(),
                    Value::Unknown(unknown) => return Err(self.unknown_value(&unknown)),
                    _ => return Err(self.error("Class name must be a valid object or a string")),
                },
            };
            if let (Value::Object(object), Some(class)) = (&value, class)
                && object.class.is_a(class.id)
            {
                return Ok(Held::Value(Value::Bool(true)));
            }
        }

        Ok(Held::Value(Value::Bool(false)))
    }

    pub fn class_constant_of(&mut self, frame: &Frame, reference: &ClassReference, name: &Operand) -> Outcome<Value> {
        let name = self.operand(frame, name)?;
        let Value::Text(text) = &name else {
            self.class_of(frame, reference)?;

            return Err(self.type_error(format!("Cannot use value of type {} as class constant name", name.type_name())));
        };
        let name = String::from_utf8_lossy(text).into_owned();
        if name.eq_ignore_ascii_case("class") {
            if let ClassReference::Value(operand) = reference {
                let value = self.operand(frame, operand)?;

                return match &value {
                    Value::Object(object) => Ok(Value::from(&*object.class.name)),
                    value => Err(self.type_error(format!("Cannot use \"::class\" on {}", value.type_name()))),
                };
            }
            if let ClassReference::Relative(relative) = reference {
                self.check_named(frame, *relative)?;
            }
            let class = self.class_of(frame, reference)?;

            return Ok(Value::from(&*class.name));
        }
        let class = self.class_of(frame, reference)?;
        let is_constant = frame.activation.is_hidden;
        let written = match reference {
            ClassReference::Named(name) if is_constant => name,
            ClassReference::Relative(relative) if is_constant => relative.name(),
            _ => title(&class.name),
        };
        if !is_constant && class.linked.declaration.backing.is_some() {
            self.check_cases(&class)?;
        }

        self.class_constant(&class, &name, written)
    }

    fn check_named(&mut self, frame: &Frame, relative: Relative) -> Outcome<()> {
        let word = relative.name();
        match &frame.activation.scope {
            None if frame.is_declaring() => Err(self.unknown("ConstantAccess", format!("\"{word}\" without a class in a constant"))),
            None if !frame.activation.is_hidden => Err(self.error(format!("Cannot use \"{word}\" in the global scope"))),
            None => Err(self.error(format!("Cannot use \"{word}\" when no class scope is active"))),
            Some(scope) if relative == Relative::Parent && scope.parent.is_none() => {
                Err(self.error("Cannot use \"parent\" when current class scope has no parent"))
            }
            Some(_) => Ok(()),
        }
    }

    pub fn check_cases(&mut self, class: &Rc<Class>) -> Outcome<()> {
        if class.is_checked.get() {
            return Ok(());
        }
        let is_text = matches!(class.linked.declaration.backing, Some(Type::Text));
        let mut known: Vec<(Name, Value)> = vec![];
        for constant in class.constants.values() {
            let Value::Object(case) = self.constant_value(class, constant, "self")? else { continue };
            if !constant.is_case {
                continue;
            }
            let value = self.field(&case, "value");
            if matches!(value, Value::Text(_)) != is_text || !matches!(value, Value::Text(_) | Value::Int(_)) {
                let backing = if is_text { "string" } else { "int" };

                return Err(self.type_error(format!("Enum case type {} does not match enum backing type {backing}", value.type_name())));
            }
            for (name, other) in &known {
                if self.is_identical(other, &value)? {
                    return Err(self.error(format!("Duplicate value in enum {} for cases {name} and {}", class.name, constant.name)));
                }
            }
            known.push((constant.name.clone(), value));
        }
        class.is_checked.set(true);

        Ok(())
    }

    pub fn class_constant(&mut self, class: &Rc<Class>, name: &str, written: &str) -> Outcome<Value> {
        let Some(constant) = class.constants.get(name).cloned() else {
            return Err(self.error(format!("Undefined constant {written}::{name}")));
        };
        let scope = self.scope();
        let is_visible = match constant.flags.visibility {
            Visibility::Public => true,
            Visibility::Private => scope.as_ref().is_some_and(|scope| scope.id == constant.scope),
            Visibility::Protected => scope.as_ref().is_some_and(|scope| scope.is_a(constant.scope) || class.is_a(scope.id)),
        };
        if !is_visible {
            return Err(self.error(format!("Cannot access {} constant {written}::{name}", word(constant.flags.visibility))));
        }
        if class.kind() == ClassKind::Trait {
            return Err(self.error(format!("Cannot access trait constant {written}::{name} directly")));
        }

        self.warn_deprecated_constant(&constant)?;

        self.constant_value(class, &constant, written)
    }

    pub fn constant_value(&mut self, class: &Rc<Class>, constant: &Rc<ClassConstant>, written: &str) -> Outcome<Value> {
        let routine = match &*constant.state.borrow() {
            Constant::Ready(value) => return Ok(value.clone()),
            Constant::Pending(routine) => Some(*routine),
            Constant::Busy => None,
        };
        let Some(routine) = routine else {
            return Err(self.unknown("ClassConstant", format!("the constant {written}::{} during its own calculation", constant.name)));
        };
        constant.state.replace(Constant::Busy);
        let scope = self.classes_by_id.get(&constant.scope).cloned();
        let result = match routine {
            Some(routine) => self.evaluate_routine(routine, scope.clone(), scope.clone()),
            None => Ok(Value::Null),
        };
        let result = result.and_then(|value| self.finish_constant(class, constant, value, scope.as_ref()));
        constant.state.replace(match &result {
            Ok(value) => Constant::Ready(value.clone()),
            Err(_) => Constant::Pending(routine),
        });

        result
    }

    fn finish_constant(&mut self, class: &Rc<Class>, constant: &ClassConstant, value: Value, scope: Option<&Rc<Class>>) -> Outcome<Value> {
        if constant.is_case {
            let mut fields = vec![Field::Set(Slot::Value(Value::from(&*constant.name)))];
            if class.linked.declaration.backing.is_some() {
                fields.push(Field::Set(Slot::Value(value)));
            }

            return Ok(Value::Object(Instance::create(class.clone(), fields, Inner::None)));
        }
        let Some(hint) = &constant.hint else { return Ok(value) };
        let name = value.value_name();
        match self.fit(value, hint, scope, None, true)? {
            Some(value) => Ok(value),
            None => {
                let owner = title(&constant.owner);

                Err(self.type_error(format!("Cannot assign {name} to class constant {owner}::{} of type {hint}", constant.name)))
            }
        }
    }

    pub fn default_of(&mut self, property: &Property) -> Outcome<Option<Value>> {
        if property.is_virtual {
            return Ok(None);
        }
        let Some(routine) = property.default else {
            return Ok(property.hint.is_none().then_some(Value::Null));
        };
        let scope = self.classes_by_id.get(&property.scope).cloned();
        let value = self.evaluate_routine(routine, scope.clone(), scope)?;

        self.fit_property(property, value, true).map(Some)
    }

    pub fn instantiate(&mut self, class: &Rc<Class>) -> Outcome<Object> {
        if class.path().is_none() {
            match &*class.name {
                "Closure" => return Err(self.error("Instantiation of class Closure is not allowed")),
                "Generator" => return Err(self.error("The \"Generator\" class is reserved for internal use and cannot be manually instantiated")),
                _ => {}
            }
        }
        let word = match class.kind() {
            ClassKind::Class if class.linked.declaration.flags.is_abstract => Some("abstract class"),
            ClassKind::Class => None,
            ClassKind::Interface => Some("interface"),
            ClassKind::Trait => Some("trait"),
            ClassKind::Enum => Some("enum"),
        };
        if let Some(word) = word {
            return Err(self.error(format!("Cannot instantiate {word} {}", title(&class.name))));
        }
        let known = class.defaults.borrow().clone();
        let fields = match known {
            Some(fields) => fields,
            None => {
                for constant in class.constants.values() {
                    self.constant_value(class, constant, "self")?;
                }
                let mut fields = vec![];
                for property in &class.slots {
                    fields.push(match self.default_of(property)? {
                        Some(value) => Field::Set(Slot::Value(value)),
                        None => Field::Uninitialized,
                    });
                }
                for found in class.statics.values() {
                    self.start_static(found)?;
                }
                *class.defaults.borrow_mut() = Some(fields.clone());

                fields
            }
        };
        let object = Instance::create(class.clone(), fields, Inner::None);
        if class.is_named("Throwable") {
            let (path, line) = self.place();
            let trace = self.trace();
            self.set_field(&object, "file", Value::from(&*path));
            self.set_field(&object, "line", Value::Int(line.into()));
            self.set_field(&object, "trace", trace);
        }

        Ok(object)
    }

    pub fn case_name(&self, object: &Object) -> Option<Name> {
        if object.class.kind() != ClassKind::Enum {
            return None;
        }
        match self.field(object, "name") {
            Value::Text(name) => Some(String::from_utf8_lossy(&name).into()),
            _ => None,
        }
    }

    pub fn constant(&mut self, names: &[Name]) -> Outcome<Value> {
        for name in names {
            if let Some(value) = self.checked_constant(name)? {
                return Ok(value);
            }
        }

        Err(self.error(format!("Undefined constant \"{}\"", names[0])))
    }

    pub fn checked_constant(&mut self, name: &str) -> Outcome<Option<Value>> {
        if ["STDIN", "STDOUT", "STDERR", "E_STRICT"].contains(&name) {
            return Err(self.unknown("ConstantAccess", format!("the constant {name}")));
        }

        Ok(self.find_constant(name))
    }

    pub fn find_constant(&self, name: &str) -> Option<Value> {
        let folder = name.rsplit_once('\\');
        let key: Name = match folder {
            Some((folder, name)) => format!("{}\\{name}", folder.to_ascii_lowercase()).into(),
            None => name.into(),
        };

        self.constants.get(&key).cloned()
    }
}
