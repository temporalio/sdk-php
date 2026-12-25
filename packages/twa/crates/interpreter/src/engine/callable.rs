use super::frame::{Bound, Frame, Held, closure_object};
use super::object::{Class, Closure, Function, Object, Target, title};
use super::property::word;
use super::{Engine, Outcome};
use crate::value::{Key, Name, Value};
use std::rc::Rc;
use twa_ir::graph::Operand;
use twa_php::declaration::{ClassKind, Visibility};

enum Lookup {
    Found(Rc<Function>),
    Hidden(Rc<Function>),
    Missing,
}

impl Engine<'_> {
    pub fn is_method_visible(&self, function: &Function, scope: Option<&Rc<Class>>) -> bool {
        match (function.flags.visibility, scope) {
            (Visibility::Public, _) => true,
            (_, None) => false,
            (Visibility::Private, Some(scope)) => function.scope == Some(scope.id),
            (Visibility::Protected, Some(scope)) => {
                let Some(owner) = function.scope.and_then(|owner| self.classes_by_id.get(&owner)) else { return false };
                let root = self.root_owner(owner, &function.name);

                scope.is_a(root.id) || root.is_a(scope.id)
            }
        }
    }

    fn root_owner(&self, owner: &Rc<Class>, name: &str) -> Rc<Class> {
        let (mut root, lower) = (owner.clone(), name.to_ascii_lowercase());
        let is_inherited = |method: &Rc<Function>| method.flags.visibility != Visibility::Private && (lower != "__construct" || method.flags.is_abstract);
        while let Some(parent) = root.parent.clone() {
            let is_open = parent.method(&lower).is_some_and(is_inherited);
            if !is_open {
                break;
            }
            root = parent;
        }

        root
    }

    fn find_method(&self, class: &Rc<Class>, name: &str) -> Lookup {
        let (lower, scope) = (name.to_ascii_lowercase(), self.scope());
        if let Some(scope) = scope.as_ref().filter(|scope| class.is_a(scope.id))
            && let Some(own) = scope.method(&lower)
            && own.flags.visibility == Visibility::Private
            && own.scope == Some(scope.id)
        {
            return Lookup::Found(own.clone());
        }
        match class.method(&lower) {
            None => Lookup::Missing,
            Some(function) if self.is_method_visible(function, scope.as_ref()) => Lookup::Found(function.clone()),
            Some(function) => Lookup::Hidden(function.clone()),
        }
    }

    pub fn check_visible(&mut self, function: &Function, class: &Class, name: &str) -> Outcome<()> {
        let scope = self.scope();
        if self.is_method_visible(function, scope.as_ref()) {
            return Ok(());
        }
        let (place, visibility) = (self.scope_text(), word(function.flags.visibility));
        let owner = function.owner.clone().unwrap_or_default();

        Err(self.error(match name {
            "__construct" => format!("Call to {visibility} {}::{}() from {place}", title(&owner), function.name),
            "__clone" => format!("Call to {visibility} {}::__clone() from {place}", title(&class.name)),
            _ => format!("Call to {visibility} method {}::{name}() from {place}", title(&owner)),
        }))
    }

    fn bound_method(&self, function: Rc<Function>, this: Option<Object>, late: Rc<Class>) -> Bound {
        Bound {
            this: this.filter(|_| !function.flags.is_static),
            scope: function.scope.and_then(|scope| self.classes_by_id.get(&scope)).cloned(),
            late: Some(late),
            ..Bound::plain(Target::User(function))
        }
    }

    pub fn method_of(&mut self, object: &Object, name: &str) -> Outcome<Bound> {
        let class = object.class.clone();
        if let Some(closure) = object.closure().filter(|_| name.eq_ignore_ascii_case("__invoke")) {
            if matches!(&closure.target, Target::User(function) if function.signature.parameters.iter().any(|parameter| parameter.hint.is_some())) {
                return Err(self.unknown("MethodCall", "__invoke of a closure with types"));
            }

            return Ok(Bound::of_closure(object, &closure));
        }
        let hidden = match self.find_method(&class, name) {
            Lookup::Found(function) => return Ok(self.bound_method(function, Some(object.clone()), class)),
            Lookup::Hidden(function) => Some(function),
            Lookup::Missing => None,
        };
        if let Some(magic) = class.method("__call").cloned() {
            let target = Target::Magic(magic.clone(), name.into());

            return Ok(Bound { target, ..self.bound_method(magic, Some(object.clone()), class) });
        }
        match hidden {
            Some(function) => self.check_visible(&function, &class, name).map(|()| self.bound_method(function, Some(object.clone()), class)),
            None => Err(self.error(format!("Call to undefined method {}::{name}()", title(&class.name)))),
        }
    }

    pub fn static_method(&mut self, class: &Rc<Class>, name: &str, forwards: bool) -> Outcome<Bound> {
        let activation = self.stack.iter().rev().find(|activation| activation.function.is_some() || activation.path.is_some()).cloned();
        let this = activation.as_ref().and_then(|activation| activation.this.clone()).filter(|this| this.class.is_a(class.id));
        let late = activation.as_ref().and_then(|activation| activation.late.clone()).filter(|_| forwards);
        let late = this.as_ref().map(|this| this.class.clone()).or(late).unwrap_or_else(|| class.clone());
        let scope = self.scope();
        let open = class.method(&name.to_ascii_lowercase()).filter(|method| self.is_method_visible(method, scope.as_ref())).cloned();
        let hidden = match open.map_or_else(|| self.find_method(class, name), Lookup::Found) {
            Lookup::Found(function) => {
                self.check_static(class, &function, &function.name)?;
                if function.flags.is_static {
                    let late = if forwards { late } else { class.clone() };

                    return Ok(self.bound_method(function, None, late));
                }
                if this.is_none() {
                    let owner = function.owner.clone().unwrap_or_default();

                    return Err(self.error(format!("Non-static method {}::{}() cannot be called statically", title(&owner), function.name)));
                }

                return Ok(self.bound_method(function, this, late));
            }
            Lookup::Hidden(function) => Some(function),
            Lookup::Missing if name.eq_ignore_ascii_case("__construct") => return Err(self.error("Cannot call constructor")),
            Lookup::Missing => None,
        };
        if let (Some(this), Some(magic)) = (&this, class.method("__call").cloned()) {
            let target = Target::Magic(magic.clone(), name.into());

            return Ok(Bound { target, ..self.bound_method(magic, Some(this.clone()), late) });
        }
        if let Some(magic) = class.method("__callstatic").cloned() {
            self.check_static(class, &magic, name)?;
            let target = Target::Magic(magic.clone(), name.into());

            return Ok(Bound { target, ..self.bound_method(magic, None, class.clone()) });
        }
        match hidden {
            Some(function) if &*function.name == "__construct" => {
                let (word, owner) = (word(function.flags.visibility), function.owner.clone().unwrap_or_default());

                Err(self.error(format!("Cannot call {word} {}::__construct()", title(&owner))))
            }
            Some(function) => self.check_visible(&function, class, name).map(|()| self.bound_method(function, this, late)),
            None => Err(self.error(format!("Call to undefined method {}::{name}()", title(&class.name)))),
        }
    }

    fn check_static(&mut self, class: &Class, function: &Function, name: &str) -> Outcome<()> {
        let owner = function.owner.clone().unwrap_or_default();
        if function.flags.is_abstract {
            return Err(self.error(format!("Cannot call abstract method {}::{name}()", title(&owner))));
        }
        if class.kind() != ClassKind::Trait || !function.flags.is_static {
            return Ok(());
        }

        self.deprecate(format!("Calling static trait method {}::{name} is deprecated, it should only be called on a class using the trait", class.name))
    }

    pub fn new_object(&mut self, class: &Rc<Class>) -> Outcome<Bound> {
        let object = self.instantiate(class)?;
        object.is_destructed.set(true);
        let constructor = class.method("__construct").cloned();
        let mut bound = match constructor {
            Some(constructor) => {
                self.check_visible(&constructor, class, "__construct")?;

                self.bound_method(constructor, Some(object.clone()), class.clone())
            }
            None => Bound::plain(Target::Nothing),
        };
        bound.created = Some(object);

        Ok(bound)
    }

    pub fn callable(&mut self, value: &Value) -> Outcome<Bound> {
        let is_relative = |value: Option<Value>| match value {
            Some(Value::Text(text)) => {
                let text = String::from_utf8_lossy(&text).to_ascii_lowercase();

                ["self", "static", "parent"].contains(&text.split("::").next().unwrap_or_default())
            }
            _ => false,
        };
        let is_old = match value {
            Value::Array(array) => {
                let has_class = matches!(array.get(&Key::Int(1)), Some(Value::Text(method)) if method.windows(2).any(|pair| pair == b"::"));

                has_class || is_relative(array.get(&Key::Int(0)))
            }
            value => is_relative(Some(value.clone())),
        };
        if is_old {
            return Err(self.unknown("Call", "a callable of an old form"));
        }

        self.called_in_scope(value)
    }

    fn called_in_scope(&mut self, value: &Value) -> Outcome<Bound> {
        let mut bound = self.called(value)?;
        let caller = self.stack.iter().rev().find(|activation| activation.function.is_some() || activation.path.is_some()).cloned();
        let Some((this, scope)) = caller.and_then(|caller| caller.this.clone().zip(caller.scope.clone())) else { return Ok(bound) };
        let is_static = bound.function().is_some_and(|function| function.flags.is_static);
        if is_static && !matches!(value, Value::Object(_)) && bound.late.as_ref().is_some_and(|late| scope.is_a(late.id)) {
            bound.late = Some(this.class.clone());
        }

        Ok(bound)
    }

    pub fn called(&mut self, value: &Value) -> Outcome<Bound> {
        match value {
            Value::Unknown(unknown) => Err(self.unknown_value(unknown)),
            Value::Object(object) => {
                if let Some(closure) = object.closure() {
                    return Ok(Bound::of_closure(object, &closure));
                }
                if let Some(function) = object.class.method("__invoke").cloned() {
                    return Ok(self.bound_method(function, Some(object.clone()), object.class.clone()));
                }

                Err(self.error(format!("Object of type {} is not callable", title(&object.class.name))))
            }
            Value::Text(text) => {
                let name = String::from_utf8_lossy(text).into_owned();
                if let Some((class, method)) = name.split_once("::") {
                    let class = self.required_class(class)?;

                    return self.static_method(&class, method, false);
                }
                let name: Name = name.strip_prefix('\\').unwrap_or(&name).into();

                self.named_function(&[name])
            }
            Value::Array(array) => {
                let (Some(owner), Some(method), 2) = (array.get(&Key::Int(0)), array.get(&Key::Int(1)), array.items.len()) else {
                    let message = if array.items.len() == 2 { "has to contain indices 0 and 1" } else { "must have exactly two elements" };

                    return Err(self.error(format!("Array callback {message}")));
                };
                let Value::Text(method) = &method else { return Err(self.error("Second array member is not a valid method")) };
                let method = String::from_utf8_lossy(method).into_owned();
                match &owner {
                    Value::Object(object) => self.method_of(object, &method),
                    Value::Text(class) => {
                        let class = self.required_class(&String::from_utf8_lossy(class))?;

                        self.static_method(&class, &method, false)
                    }
                    _ => Err(self.error("First array member is not a valid class name or object")),
                }
            }
            _ => Err(self.error(format!("Value of type {} is not callable", value.type_name()))),
        }
    }

    pub fn is_callable_value(&mut self, value: &Value) -> Outcome<bool> {
        let depth = self.stack.len();
        let library = if let Value::Text(text) = value { String::from_utf8_lossy(text).to_ascii_lowercase() } else { String::new() };
        if super::call::is_internal("function", &library) {
            return Ok(true);
        }
        let result = self.callable(value);
        self.stack.truncate(depth);
        match result {
            Ok(_) => Ok(true),
            Err(crate::host::Stop::Thrown(Value::Object(error))) if error.class.is_named("Error") => Ok(false),
            Err(stop) => Err(stop),
        }
    }

    pub fn callable_of(&mut self, frame: &mut Frame, target: &Operand) -> Outcome<Held> {
        let Operand::Register(register) = target else { return Err(self.unknown("PartialApplication", "no call")) };
        let Held::Call(bound) = std::mem::take(&mut frame.registers[*register]) else { return Err(self.unknown("PartialApplication", "no call")) };

        self.closure_from(*bound).map(Held::Value)
    }

    pub fn closure_from(&mut self, bound: Bound) -> Outcome<Value> {
        if let Some(object) = bound.closure {
            return Ok(Value::Object(object));
        }
        let class = self.known_class("Closure")?;
        let closure =
            Closure { target: bound.target, this: bound.this, scope: bound.scope, late: bound.late, captures: bound.captures, is_from_callable: true };

        Ok(Value::Object(closure_object(class, closure)))
    }
}
