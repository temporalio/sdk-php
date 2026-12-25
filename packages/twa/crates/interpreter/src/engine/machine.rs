use super::frame::Arguments;
use super::object::{self, Inner, Property, StaticState};
use super::{Engine, call::is_internal};
use crate::host::{self, Class, Content, Frame, Handler, Kind, Level, Machine, Method, Stop, View};
use crate::value::{Array, Bytes, Key, Name, Object, Slot, Value};
use std::rc::Rc;
use twa_php::declaration::{ClassKind, Visibility};

fn visibility(kind: Visibility, owner: &Name) -> host::Visibility {
    match kind {
        Visibility::Public => host::Visibility::Public,
        Visibility::Protected => host::Visibility::Protected,
        Visibility::Private => host::Visibility::Private(owner.clone()),
    }
}

fn field(property: &Property, content: Content) -> host::Field {
    host::Field { name: Key::Text(property.name.as_bytes().into()), visibility: visibility(property.flags.visibility, &property.owner), content }
}

fn content(property: &Property, value: Option<Slot>) -> Content {
    match value {
        Some(slot) => Content::Slot(slot),
        None => Content::Uninitialized(property.hint.as_ref().map_or_else(|| "mixed".into(), ToString::to_string)),
    }
}

fn public(name: &str, value: Value) -> host::Field {
    host::Field { name: Key::Text(name.as_bytes().into()), visibility: host::Visibility::Public, content: Content::Slot(Slot::Value(value)) }
}

fn by_owner<T>(class: &object::Class, mut items: Vec<T>, scope: impl Fn(&T) -> object::ClassId) -> Vec<T> {
    items.sort_by_key(|item| {
        let mut owner = Some(class);
        std::iter::from_fn(|| {
            let current = owner.filter(|current| current.id != scope(item))?;
            owner = current.parent.as_deref();

            Some(())
        })
        .count()
    });

    items
}

impl Machine for Engine<'_> {
    fn print(&mut self, text: &[u8]) -> Result<(), Stop> {
        self.write(text)
    }

    fn notice(&mut self, level: Level, message: &str) -> Result<(), Stop> {
        self.report(level.number(), message)
    }

    fn raise(&mut self, class: &str, message: &str) -> Stop {
        self.throw(class, message)
    }

    fn call(&mut self, callee: &Value, arguments: Vec<(Option<Name>, Slot)>) -> Result<Value, Stop> {
        let mut passed = Arguments::default();
        for (name, slot) in arguments {
            match name {
                Some(name) => passed.named.push((name, slot)),
                None => passed.positional.push(Some(slot)),
            }
        }

        self.call_value(callee, passed)
    }

    fn text(&mut self, value: &Value) -> Result<Bytes, Stop> {
        self.text_of(value)
    }

    fn is_callable(&mut self, value: &Value) -> Result<bool, Stop> {
        self.is_callable_value(value)
    }

    fn compare(&mut self, left: &Value, right: &Value, is_identical: bool) -> Result<bool, Stop> {
        if is_identical { self.is_identical(left, right) } else { self.is_equal(left, right) }
    }

    fn order(&mut self, left: &Value, right: &Value) -> Result<i64, Stop> {
        self.compare_values(left, right)
    }

    fn is_strict(&self) -> bool {
        self.stack.iter().rev().nth(1).is_some_and(|caller| caller.is_strict) && (!self.bound.is_forwarded || self.bound.is_compiled_call)
    }

    fn object(&mut self, object: &Object) -> Result<View, Stop> {
        let mut fields = vec![];
        if object.class.method("__debuginfo").is_some() {
            return Err(self.unknown("MethodCall", "a view of an object with __debugInfo"));
        }
        match &*object.inner.borrow() {
            Inner::Closure(closure) if closure.has_state() => return Err(self.unknown("Closure", "a view of a closure with variables")),
            Inner::Closure(closure) => fields.extend(Self::closure_fields(closure).into_iter().map(|(name, value)| public(&name, value))),
            Inner::Generator(generator) => {
                if let Some(function) = &generator.function {
                    let owner = function.owner.iter().map(|owner| format!("{owner}::")).collect::<String>();
                    fields.push(public("function", format!("{owner}{}", function.name).into()));
                }
            }
            Inner::None => {}
        }
        for (property, state) in object.class.slots.iter().zip(&*object.fields.borrow()) {
            match state {
                _ if property.is_virtual => {}
                object::Field::Set(slot) => fields.push(field(property, Content::Slot(slot.clone()))),
                object::Field::Uninitialized => fields.push(field(property, content(property, None))),
                object::Field::Unset if property.hint.is_some() => fields.push(field(property, content(property, None))),
                object::Field::Unset if self.stack.iter().any(|activation| activation.name.as_deref() == Some("__destruct")) => {
                    return Err(self.unknown("Unset", "a view of an object that loses a property"));
                }
                object::Field::Unset => {}
            }
        }
        for (key, slot) in &object.extra.borrow().items {
            let name = Key::Text(key.bytes());
            fields.push(host::Field { name, visibility: host::Visibility::Public, content: Content::Slot(slot.clone()) });
        }

        Ok(View { class: object.class.name.clone(), handle: object.id, case: self.case_name(object), fields })
    }

    fn class(&mut self, name: &str, loads: bool) -> Result<Option<Class>, Stop> {
        Ok(self.find_class(name, loads)?.map(|class| Class {
            name: class.name.clone(),
            kind: match class.kind() {
                ClassKind::Class => Kind::Class,
                ClassKind::Interface => Kind::Interface,
                ClassKind::Trait => Kind::Trait,
                ClassKind::Enum => Kind::Enum,
            },
            parent: class.parent.as_ref().map(|parent| parent.name.clone()),
            place: class.path().map(|path| (path, class.linked.declaration.line)),
        }))
    }

    fn is_a(&mut self, class: &str, parent: &str) -> Result<bool, Stop> {
        let (class, parent) = (self.find_class(class, false)?, self.find_class(parent, false)?);

        Ok(class.zip(parent).is_some_and(|(class, parent)| class.is_a(parent.id)))
    }

    fn methods(&mut self, class: &str) -> Result<Vec<Method>, Stop> {
        let Some(class) = self.find_class(class, false)? else { return Ok(vec![]) };

        Ok(class
            .methods
            .values()
            .map(|method| {
                let owner = method.owner.clone().unwrap_or_default();

                Method {
                    name: method.name.clone(),
                    visibility: visibility(method.flags.visibility, &owner),
                    class: owner,
                    is_static: method.flags.is_static,
                    is_abstract: method.flags.is_abstract,
                }
            })
            .collect())
    }

    fn properties(&mut self, class: &str) -> Result<Vec<host::Field>, Stop> {
        let Some(class) = self.find_class(class, false)? else { return Ok(vec![]) };
        let mut fields = vec![];
        for property in by_owner(&class, class.slots.iter().collect(), |property| property.scope) {
            let content = if property.is_virtual { Content::Virtual } else { content(property, self.default_of(property)?.map(Slot::Value)) };
            fields.push(field(property, content));
        }
        for found in by_owner(&class, class.statics.values().collect(), |found| found.property.scope) {
            let ready = match &*found.state.borrow() {
                StaticState::Ready(cell) => Some(Some(cell.borrow().clone())),
                StaticState::Uninitialized => Some(None),
                StaticState::Pending => None,
            };
            let value = match ready {
                Some(value) => value,
                None => self.default_of(&found.property)?,
            };
            fields.push(field(&found.property, content(&found.property, value.map(Slot::Value))));
        }

        Ok(fields)
    }

    fn alias(&mut self, class: &str, alias: &str) -> Result<bool, Stop> {
        let Some(class) = self.find_class(class, false)? else { return Ok(false) };
        let alias: Name = alias.strip_prefix('\\').unwrap_or(alias).to_ascii_lowercase().into();
        if self.classes.contains_key(&alias) || is_internal("class", &alias) {
            return Ok(false);
        }
        self.classes.insert(alias, class);

        Ok(true)
    }

    fn has_function(&self, name: &str) -> bool {
        let lower = name.strip_prefix('\\').unwrap_or(name).to_ascii_lowercase();

        self.functions.contains_key(&*lower) || self.library.function(&lower).is_some() || is_internal("function", &lower)
    }

    fn constant(&mut self, name: &str) -> Result<Option<Value>, Stop> {
        let name = name.strip_prefix('\\').unwrap_or(name);
        if let Some((class, constant)) = name.split_once("::") {
            let Some(class) = self.find_class(class, true)? else { return Ok(None) };
            let Some(found) = class.constants.get(constant) else { return Ok(None) };
            if found.attributes.iter().any(|attribute| attribute.name.eq_ignore_ascii_case("Deprecated")) {
                return Err(self.unknown("ClassConstant", "a deprecated constant with a name that the program calculates"));
            }

            return self.class_constant(&class, constant, &class.name).map(Some);
        }

        self.checked_constant(name)
    }

    fn define(&mut self, name: &str, value: Value) -> Result<bool, Stop> {
        if name == "__COMPILER_HALT_OFFSET__" {
            return Err(self.unknown("HaltCompiler", "a constant with the name of the offset"));
        }

        Ok(self.define_constant(name, value))
    }

    fn frames(&self) -> Vec<Frame> {
        let stack: Vec<_> = self.stack.iter().filter(|activation| !activation.is_hidden).collect();
        let is_library = stack.last().is_some_and(|last| last.function.is_none() && last.path.is_none());
        let end = stack.len() - usize::from(is_library);
        let mut frames = vec![];
        for position in (1..end).rev() {
            let (activation, caller) = (stack[position], stack[position - 1]);
            let function = activation.function.as_ref();
            let is_eval = activation.name.is_none();
            let arguments = Self::present_arguments(activation).into_iter().map(|value| (None, value)).collect::<Vec<_>>();
            let named = activation.named.iter().map(|(name, slot)| (Some(name.clone()), slot.value()));
            frames.push(Frame {
                function: Some(activation.name.clone().unwrap_or_else(|| "eval".into())),
                class: activation
                    .scope
                    .as_ref()
                    .filter(|_| !is_eval && function.is_some_and(|function| function.scope.is_some()))
                    .map(|scope| scope.name.clone()),
                late_class: activation.late.as_ref().map(|late| late.name.clone()),
                object: activation.this.clone().filter(|_| !is_eval && function.is_some()).map(Value::Object),
                is_static: function.is_some_and(|function| function.flags.is_static) || activation.this.is_none(),
                arguments: arguments.into_iter().chain(named).collect(),
                file: caller.path.clone(),
                line: caller.path.is_some().then(|| caller.line.get()),
            });
        }

        frames
    }

    fn variables(&mut self) -> Result<Vec<(Name, Slot)>, Stop> {
        let caller = self.stack.iter().rev().find(|activation| activation.path.is_some() && !activation.is_hidden).cloned();
        let Some(caller) = caller else { return Ok(vec![]) };
        let variables = caller.variables.borrow();
        let shown = variables.cells.iter().filter(|(name, _)| &***name != "this");
        let mut result = vec![];
        if Rc::ptr_eq(&caller.variables, &self.globals) {
            let path = caller.path.as_deref().unwrap_or_default();
            let mut arguments = Array::default();
            arguments.push(Slot::Value(path.into()));
            result.extend(["_GET", "_POST", "_COOKIE", "_FILES"].map(|name| (name.into(), Slot::Value(Array::default().into()))));
            result.push(("argv".into(), Slot::Value(arguments.into())));
            result.push(("argc".into(), Slot::Value(Value::Int(1))));
        }
        result.extend(shown.filter_map(|(name, cell)| {
            let cell = cell.as_ref()?;
            let slot = if Rc::strong_count(cell) > 1 { Slot::Reference(cell.clone()) } else { Slot::Value(cell.borrow().clone()) };

            Some((name.clone(), slot))
        }));

        Ok(result)
    }

    fn trigger(&mut self, level: i64, message: &str) -> Result<(), Stop> {
        self.report(level, message)
    }

    fn reporting(&mut self, level: Option<i64>) -> i64 {
        let old = self.reporting;
        self.reporting = level.unwrap_or(old);

        old
    }

    fn set_handler(&mut self, handler: Handler, value: Option<Value>, levels: i64) -> Result<Value, Stop> {
        let old = match handler {
            Handler::Error => {
                let old = self.error_handlers.last().and_then(|(handler, _)| handler.clone());
                self.error_handlers.push((value, levels));

                old
            }
            Handler::Exception => {
                let old = self.exception_handlers.last().cloned().flatten();
                self.exception_handlers.push(value);

                old
            }
        };

        Ok(old.unwrap_or(Value::Null))
    }

    fn restore_handler(&mut self, handler: Handler) {
        match handler {
            Handler::Error => drop(self.error_handlers.pop()),
            Handler::Exception => drop(self.exception_handlers.pop()),
        }
    }

    fn add_loader(&mut self, loader: Value, is_first: bool) -> Result<(), Stop> {
        let position = if is_first { 0 } else { self.loaders.len() };
        let bound = self.callable(&loader)?;
        self.loaders.insert(position, bound);

        Ok(())
    }

    fn collect_cycles(&mut self) -> Result<i64, Stop> {
        Err(self.unknown("FunctionCall", "a collection of cycles"))
    }
}
