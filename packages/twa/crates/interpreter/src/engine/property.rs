use super::frame::Held;
use super::object::{Class, Field, Property, StaticProperty, StaticState, title};
use super::place::Root;
use super::{Engine, Outcome};
use crate::value::{Cell, Key, Name, Object, Slot, Value, cell};
use std::rc::Rc;
use twa_php::declaration::{ClassKind, Type, Visibility};
use twa_php::language::Mode;

const LIMIT: f64 = 9.223_372_036_854_776e18;
const INDIRECT: &str = "indirectly modify";

pub enum Found {
    Slot(usize),
    Missing,
    Hidden(&'static str),
}

pub fn word(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Public => "public",
        Visibility::Protected => "protected",
        Visibility::Private => "private",
    }
}

fn is_visible(class: &Class, visibility: Visibility, owner: usize, scope: Option<&Rc<Class>>) -> bool {
    match (visibility, scope) {
        (Visibility::Public, _) => true,
        (_, None) => false,
        (Visibility::Private, Some(scope)) => scope.id == owner,
        (Visibility::Protected, Some(scope)) => scope.is_a(owner) || class.ancestor(owner).is_some_and(|owner| owner.is_a(scope.id)),
    }
}

impl Property {
    pub fn refuses_array(&self) -> bool {
        self.hint.as_ref().is_some_and(|hint| !admits_array(hint))
    }
}

impl Engine<'_> {
    pub fn scope(&self) -> Option<Rc<Class>> {
        self.stack.last().and_then(|activation| activation.scope.clone())
    }

    pub fn scope_text(&self) -> String {
        self.scope().map_or_else(|| "global scope".into(), |scope| format!("scope {}", title(&scope.name)))
    }

    pub fn find_property(&self, class: &Class, name: &str) -> Found {
        let scope = self.scope();
        if let Some(scope) = scope.as_ref().filter(|scope| scope.id != class.id) {
            let is_own = |property: &Rc<Property>| property.scope == scope.id && property.flags.visibility == Visibility::Private && &*property.name == name;
            if let Some(position) = class.slots.iter().position(is_own) {
                return Found::Slot(position);
            }
        }
        let Some(position) = class.properties.get(name).copied() else { return Found::Missing };
        let property = &class.slots[position];
        if is_visible(class, property.flags.visibility, property.scope, scope.as_ref()) {
            return Found::Slot(position);
        }
        if property.flags.visibility == Visibility::Private && property.scope != class.id {
            return Found::Missing;
        }

        Found::Hidden(word(property.flags.visibility))
    }

    fn member(&mut self, object: &Object, name: &str) -> Outcome<Found> {
        if object.class.statics.contains_key(name) {
            return Err(self.unknown("PropertyAccess", "a static property of an object"));
        }

        Ok(self.find_property(&object.class, name))
    }

    fn is_inside_hook(&self, object: &Object, property: &Property) -> bool {
        let Some(activation) = self.stack.last() else { return false };
        let Some(function) = &activation.function else { return false };
        let is_same = activation.this.as_ref().is_some_and(|this| Rc::ptr_eq(this, object));

        is_same && function.name.strip_prefix('$').and_then(|name| name.split("::").next()) == Some(&property.name)
    }

    fn check_name(&mut self, name: &str) -> Outcome<()> {
        if name.starts_with('\0') {
            return Err(self.error("Cannot access property starting with \"\\0\""));
        }

        Ok(())
    }

    pub fn property(&mut self, value: &Value, name: &Name, mode: Mode) -> Outcome<Value> {
        let kind = value.value_name();
        match value {
            Value::Object(object) => self.object_property(object, name, mode),
            Value::Unknown(_) => Ok(value.clone()),
            _ => match mode {
                Mode::Value | Mode::Property | Mode::List => {
                    self.warn(format!("Attempt to read property \"{name}\" on {kind}"))?;

                    Ok(Value::Null)
                }
                Mode::Update => Err(self.error(format!("Attempt to assign property \"{name}\" on {kind}"))),
                Mode::Step => Err(self.error(format!("Attempt to increment/decrement property \"{name}\" on {kind}"))),
                Mode::Quiet | Mode::IsSet | Mode::IsEmpty | Mode::Exists | Mode::Raw => Ok(Value::Null),
            },
        }
    }

    pub fn object_property(&mut self, object: &Object, name: &Name, mode: Mode) -> Outcome<Value> {
        let is_quiet = matches!(mode, Mode::Quiet | Mode::IsSet | Mode::IsEmpty);
        let found = self.member(object, name)?;
        match found {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                if property.is_hooked() && !self.is_inside_hook(object, &property) {
                    if let Some(get) = &property.get {
                        return self.invoke_method(object, get, vec![].into()).map(Held::into_value);
                    }
                    if property.is_virtual {
                        return Err(self.error(format!("Property {}::${name} is write-only", property.owner)));
                    }
                }
                let field = object.fields.borrow()[position].clone();
                match field {
                    Field::Set(slot) => return Ok(slot.value()),
                    Field::Uninitialized if is_quiet => return Ok(Value::Null),
                    Field::Uninitialized => return Err(self.uninitialized(&property)),
                    Field::Unset => {
                        if let Some(value) = self.magic_read(object, name, mode)? {
                            return match property.hint {
                                Some(_) => Err(self.unknown("PropertyAccess", "a value of __get for a property with a type")),
                                None => Ok(value),
                            };
                        }
                        if property.hint.is_some() && !is_quiet {
                            return Err(self.uninitialized(&property));
                        }
                    }
                }
            }
            Found::Missing => {
                let found = object.extra.borrow().get(&Key::text(name.as_bytes()));
                if let Some(value) = found {
                    return Ok(value);
                }
                if let Some(value) = self.magic_read(object, name, mode)? {
                    return Ok(value);
                }
                self.check_name(name)?;
                if matches!(mode, Mode::Update | Mode::Step) {
                    self.create_dynamic(object, name)?;
                    object.extra.borrow_mut().insert(Key::text(name.as_bytes()), Slot::Value(Value::Null));
                }
            }
            Found::Hidden(word) => {
                if let Some(value) = self.magic_read(object, name, mode)? {
                    return Ok(value);
                }
                if !is_quiet {
                    return Err(self.hidden(object, name, word));
                }
            }
        }
        if !is_quiet {
            self.warn(format!("Undefined property: {}::${name}", title(&object.class.name)))?;
        }

        Ok(Value::Null)
    }

    fn uninitialized(&mut self, property: &Property) -> crate::host::Stop {
        self.error(format!("Typed property {}::${} must not be accessed before initialization", title(&property.owner), property.name))
    }

    fn hidden(&mut self, object: &Object, name: &str, word: &str) -> crate::host::Stop {
        self.error(format!("Cannot access {word} property {}::${name}", title(&object.class.name)))
    }

    fn magic(&mut self, object: &Object, name: &Name, method: &str, mark: char, arguments: Vec<Value>) -> Outcome<Option<Held>> {
        let Some(function) = object.class.method(method).cloned() else { return Ok(None) };
        let guard = (name.clone(), mark);
        if !object.guards.borrow_mut().insert(guard.clone()) {
            return Ok(None);
        }
        let result = self.invoke_method(object, &function, arguments.into());
        object.guards.borrow_mut().remove(&guard);

        result.map(Some)
    }

    fn magic_read(&mut self, object: &Object, name: &Name, mode: Mode) -> Outcome<Option<Value>> {
        let argument = || vec![Value::from(&**name)];
        if matches!(mode, Mode::Quiet | Mode::IsSet | Mode::IsEmpty) {
            let exists = self.magic(object, name, "__isset", 'i', argument())?.map(Held::into_value);
            match exists.map(|exists| self.truth(&exists)).transpose()? {
                None if mode != Mode::Quiet => return Ok(None),
                Some(false) => return Ok(Some(Value::Null)),
                Some(true) if mode == Mode::IsSet => return Ok(Some(Value::Bool(true))),
                _ => {}
            }
        }

        Ok(self.magic(object, name, "__get", 'g', argument())?.map(Held::into_value))
    }

    fn check_write(&mut self, object: &Object, property: &Property, is_set: bool, verb: &str) -> Outcome<()> {
        let (owner, name) = (title(&property.owner).to_owned(), property.name.clone());
        let scope = self.scope();
        if property.flags.is_readonly && is_set {
            return Err(self.error(format!("Cannot {verb} readonly property {owner}::${name}")));
        }
        let writes = property.flags.write_visibility.or(property.flags.is_readonly.then_some(Visibility::Protected));
        let Some(visibility) = writes else { return Ok(()) };
        if is_visible(&object.class, visibility, property.scope, scope.as_ref()) {
            return Ok(());
        }
        let place = self.scope_text();
        let has_word = property.flags.write_visibility.is_some();

        Err(self.error(match property.flags.is_readonly && !has_word {
            true => format!("Cannot {verb} protected(set) readonly property {owner}::${name} from {place}"),
            false => format!(
                "Cannot {verb} {}(set) {}property {owner}::${name} from {place}",
                word(visibility),
                if property.flags.is_readonly { "readonly " } else { "" }
            ),
        }))
    }

    pub fn fit_property(&mut self, property: &Property, value: Value, is_strict: bool) -> Outcome<Value> {
        let Some(hint) = &property.hint else { return Ok(value) };
        let (name, steps) = (value.value_name(), self.steps);
        if matches!(value, Value::Float(number) if number.abs() == LIMIT) {
            return Err(self.unknown("PropertyAccess", "a number over the limit in a property with a type"));
        }
        match self.fitting(value, hint, property.scope, is_strict)? {
            _ if self.steps != steps => Err(self.unknown("PropertyAccess", "a call during a store in a property with a type")),
            Some(value) => Ok(value),
            None => {
                let owner = title(&property.owner);

                Err(self.type_error(format!("Cannot assign {name} to property {owner}::${} of type {hint}", property.name)))
            }
        }
    }

    pub fn refused_array(&mut self, property: &Property) -> crate::host::Stop {
        let hint = property.hint.as_ref().map(ToString::to_string).unwrap_or_default();

        self.type_error(format!("Cannot auto-initialize an array inside property {}::${} of type {hint}", title(&property.owner), property.name))
    }

    pub fn assign_property(&mut self, object: &Object, name: &Name, value: Value) -> Outcome<Value> {
        match self.member(object, name)? {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                if property.is_hooked() && !self.is_inside_hook(object, &property) {
                    if let Some(set) = &property.set {
                        self.check_write(object, &property, false, "modify")?;
                        self.invoke_method(object, set, vec![value.clone()].into())?;

                        return Ok(value);
                    }
                    if property.is_virtual {
                        return Err(self.error(format!("Property {}::${name} is read-only", property.owner)));
                    }
                }
                let field = object.fields.borrow()[position].clone();
                if matches!(field, Field::Unset) && self.magic(object, name, "__set", 's', vec![Value::from(&**name), value.clone()])?.is_some() {
                    return Ok(value);
                }
                let is_reopened = object.reopened.borrow().contains(&position);
                self.check_write(object, &property, matches!(field, Field::Set(_)) && !is_reopened, "modify")?;
                if let Field::Set(Slot::Reference(cell)) = &field
                    && Rc::strong_count(cell) > 2
                {
                    return self.assign_cell(cell, value);
                }
                let value = self.fit_property(&property, value, self.is_strict_now())?;
                object.reopened.borrow_mut().retain(|known| *known != position);
                let old = std::mem::replace(&mut object.fields.borrow_mut()[position], Field::Set(Slot::Value(value.clone())));
                drop(old);

                Ok(value)
            }
            Found::Missing => {
                let key = Key::text(name.as_bytes());
                let old = object.extra.borrow().items.get(&key).cloned();
                if let Some(old) = old {
                    if let Slot::Reference(cell) = old {
                        return self.assign_cell(&cell, value);
                    }
                    object.extra.borrow_mut().insert(key, Slot::Value(value.clone()));

                    return Ok(value);
                }
                if self.magic(object, name, "__set", 's', vec![Value::from(&**name), value.clone()])?.is_some() {
                    return Ok(value);
                }
                self.create_dynamic(object, name)?;
                object.extra.borrow_mut().insert(key, Slot::Value(value.clone()));

                Ok(value)
            }
            Found::Hidden(word) => {
                if self.magic(object, name, "__set", 's', vec![Value::from(&**name), value.clone()])?.is_some() {
                    return Ok(value);
                }

                Err(self.hidden(object, name, word))
            }
        }
    }

    fn create_dynamic(&mut self, object: &Object, name: &Name) -> Outcome<()> {
        self.check_name(name)?;
        let class = object.class.clone();
        if class.is_named("Closure") {
            return Err(self.error(format!("Cannot create dynamic property Closure::${name}")));
        }
        let is_closed = ["Generator", "WeakReference", "WeakMap"].iter().any(|closed| class.is_named(closed));
        if class.linked.declaration.flags.is_readonly || class.kind() == ClassKind::Enum || is_closed {
            return Err(self.error(format!("Cannot create dynamic property {}::${name}", title(&class.name))));
        }
        let mut ancestor = Some(&class);
        while let Some(current) = ancestor {
            if current.name.eq_ignore_ascii_case("stdClass")
                || current.linked.declaration.attributes.iter().any(|attribute| attribute.name.eq_ignore_ascii_case("AllowDynamicProperties"))
            {
                return Ok(());
            }
            ancestor = current.parent.as_ref();
        }

        self.deprecate(format!("Creation of dynamic property {}::${name} is deprecated", title(&class.name)))
    }

    pub fn open_property(&mut self, object: &Object, name: &Name, is_unset: bool, is_array: bool) -> Outcome<Root> {
        match self.member(object, name)? {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                if property.is_hooked() && !self.is_inside_hook(object, &property) {
                    let held = match &property.get {
                        Some(get) => self.invoke_method(object, get, vec![].into())?,
                        None => return Err(self.unknown("PropertyHook", "a change inside a property without a get hook")),
                    };

                    return match held {
                        Held::Cell(cell) => Ok(Root::Cell(cell)),
                        Held::Value(value @ Value::Object(_)) => Ok(Root::Temporary(value)),
                        _ => Err(self.error(format!("Indirect modification of {}::${name} is not allowed", title(&property.owner)))),
                    };
                }
                let refuses_array = is_array && !is_unset && property.refuses_array();
                let field = object.fields.borrow()[position].clone();
                if let Field::Set(slot) = &field {
                    let value = slot.value();
                    if matches!(value, Value::Object(_)) {
                        return Ok(Root::Temporary(value));
                    }
                    self.check_write(object, &property, true, INDIRECT)?;
                    if refuses_array && matches!(value, Value::Null | Value::Bool(false)) {
                        return Err(self.refused_array(&property));
                    }

                    return Ok(Root::Field(object.clone(), position));
                }
                if matches!(field, Field::Unset)
                    && let Some(root) = self.open_magic(object, name)?
                {
                    return Ok(root);
                }
                if is_unset {
                    return Ok(Root::Temporary(Value::Null));
                }
                if property.flags.is_readonly {
                    return Err(self.error(format!("Cannot indirectly modify readonly property {}::${name}", title(&property.owner))));
                }
                self.check_write(object, &property, false, INDIRECT)?;
                if refuses_array {
                    return Err(self.refused_array(&property));
                }
                if !is_array {
                    return Ok(Root::Temporary(Value::Null));
                }
                object.fields.borrow_mut()[position] = Field::Set(Slot::Value(Value::Null));

                Ok(Root::Field(object.clone(), position))
            }
            Found::Missing => {
                let key = Key::text(name.as_bytes());
                if object.extra.borrow().items.contains_key(&key) {
                    return Ok(Root::Extra(object.clone(), key));
                }
                if let Some(root) = self.open_magic(object, name)? {
                    return Ok(root);
                }
                if is_unset {
                    return Err(self.unknown("Unset", "a part of an absent property"));
                }
                self.create_dynamic(object, name)?;
                object.extra.borrow_mut().insert(key.clone(), Slot::Value(Value::Null));

                Ok(Root::Extra(object.clone(), key))
            }
            Found::Hidden(word) => match self.open_magic(object, name)? {
                Some(root) => Ok(root),
                None => Err(self.hidden(object, name, word)),
            },
        }
    }

    fn open_magic(&mut self, object: &Object, name: &Name) -> Outcome<Option<Root>> {
        let Some(held) = self.magic(object, name, "__get", 'g', vec![Value::from(&**name)])? else { return Ok(None) };
        if let Held::Cell(cell) = held {
            return Ok(Some(Root::Cell(cell)));
        }
        let value = held.into_value();
        if !matches!(value, Value::Object(_)) {
            self.note(format!("Indirect modification of overloaded property {}::${name} has no effect", title(&object.class.name)))?;
        }

        Ok(Some(Root::Temporary(value)))
    }

    pub fn property_cell(&mut self, object: &Object, name: &Name) -> Outcome<Cell> {
        match self.member(object, name)? {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                if property.is_hooked() && !self.is_inside_hook(object, &property) {
                    return Err(self.unknown("PropertyHook", "a reference to a property with a hook"));
                }
                let field = object.fields.borrow()[position].clone();
                match &field {
                    Field::Set(slot) => {
                        let value = slot.value();
                        let is_guarded = property.flags.is_readonly || property.flags.write_visibility.is_some();
                        if is_guarded && matches!(value, Value::Object(_)) && self.check_write(object, &property, true, INDIRECT).is_err() {
                            return Ok(cell(value));
                        }
                        self.check_write(object, &property, true, INDIRECT)?;
                    }
                    Field::Uninitialized | Field::Unset => {
                        if matches!(field, Field::Unset)
                            && let Some(root) = self.open_magic(object, name)?
                        {
                            if property.hint.is_some() {
                                return Err(self.unknown("PropertyAccess", "a value of __get for a property with a type"));
                            }
                            return Ok(root_cell(root));
                        }
                        if property.flags.is_readonly {
                            return Err(self.error(format!("Cannot indirectly modify readonly property {}::${name}", title(&property.owner))));
                        }
                        self.check_write(object, &property, false, INDIRECT)?;
                        if property.hint.as_ref().is_some_and(|hint| !admits_null(hint)) {
                            let owner = title(&property.owner);

                            return Err(self.error(format!("Cannot access uninitialized non-nullable property {owner}::${name} by reference")));
                        }
                        object.fields.borrow_mut()[position] = Field::Set(Slot::Value(Value::Null));
                    }
                }
                let found = match &mut object.fields.borrow_mut()[position] {
                    Field::Set(slot) => slot.refer(),
                    Field::Uninitialized | Field::Unset => cell(Value::Null),
                };
                self.hold_type(&found, &property);

                Ok(found)
            }
            Found::Missing => {
                let key = Key::text(name.as_bytes());
                let is_known = object.extra.borrow().items.contains_key(&key);
                if !is_known {
                    if let Some(root) = self.open_magic(object, name)? {
                        return Ok(root_cell(root));
                    }
                    self.create_dynamic(object, name)?;
                    object.extra.borrow_mut().insert(key.clone(), Slot::Value(Value::Null));
                }

                Ok(object.extra.borrow_mut().items[&key].refer())
            }
            Found::Hidden(word) => match self.open_magic(object, name)? {
                Some(root) => Ok(root_cell(root)),
                None => Err(self.hidden(object, name, word)),
            },
        }
    }

    pub fn bind_property(&mut self, object: &Object, name: &Name, bound: Cell) -> Outcome<Held> {
        if object.class.method("__get").is_some() {
            return Err(self.unknown("Assignment", "a reference in a property of an object with __get"));
        }
        let value = bound.borrow().clone();
        match self.member(object, name)? {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                if property.is_hooked() || property.flags.is_readonly || property.flags.write_visibility.is_some() {
                    return Err(self.unknown("Assignment", "a reference in a property with hooks or a write limit"));
                }
                let value = self.fit_property(&property, value, self.is_strict_now())?;
                bound.replace(value);
                self.hold_type(&bound, &property);
                let old = std::mem::replace(&mut object.fields.borrow_mut()[position], Field::Set(Slot::Reference(bound.clone())));
                drop(old);
            }
            Found::Missing => {
                let key = Key::text(name.as_bytes());
                let is_known = object.extra.borrow().items.contains_key(&key);
                if !is_known {
                    self.create_dynamic(object, name)?;
                }
                object.extra.borrow_mut().insert(key, Slot::Reference(bound.clone()));
            }
            Found::Hidden(word) => return Err(self.hidden(object, name, word)),
        }
        let value = bound.borrow().clone();

        Ok(Held::Value(value))
    }

    pub fn unset_property(&mut self, object: &Object, name: &Name) -> Outcome<()> {
        let argument = || vec![Value::from(&**name)];
        match self.member(object, name)? {
            Found::Slot(position) => {
                let property = object.class.slots[position].clone();
                let owner = title(&property.owner);
                if property.is_hooked() {
                    return Err(self.error(format!("Cannot unset hooked property {}::${name}", title(&object.class.name))));
                }
                let field = object.fields.borrow()[position].clone();
                if matches!(field, Field::Unset) && self.magic(object, name, "__unset", 'u', argument())?.is_some() {
                    return Ok(());
                }
                let is_reopened = object.reopened.borrow().contains(&position);
                if property.flags.is_readonly && matches!(field, Field::Set(_)) && !is_reopened {
                    return Err(self.error(format!("Cannot unset readonly property {owner}::${name}")));
                }
                let writes = property.flags.write_visibility.or(property.flags.is_readonly.then_some(Visibility::Protected));
                if let Some(visibility) = writes
                    && !is_visible(&object.class, visibility, property.scope, self.scope().as_ref())
                {
                    let (place, readonly) = (self.scope_text(), if property.flags.is_readonly { "readonly " } else { "" });

                    return Err(self.error(format!("Cannot unset {}(set) {readonly}property {owner}::${name} from {place}", word(visibility))));
                }
                let old = std::mem::replace(&mut object.fields.borrow_mut()[position], Field::Unset);
                drop(old);

                Ok(())
            }
            Found::Missing => {
                let removed = object.extra.borrow_mut().remove(&Key::text(name.as_bytes()));
                if removed.is_none() && self.magic(object, name, "__unset", 'u', argument())?.is_none() {
                    self.check_name(name)?;
                }

                Ok(())
            }
            Found::Hidden(word) => match self.magic(object, name, "__unset", 'u', argument())? {
                Some(_) => Ok(()),
                None => Err(self.hidden(object, name, word)),
            },
        }
    }

    pub fn static_property<'c>(&mut self, class: &'c Rc<Class>, name: &str, warns: bool) -> Outcome<Option<&'c StaticProperty>> {
        let Some(found) = class.statics.get(name) else {
            return if warns { Err(self.error(format!("Access to undeclared static property {}::${name}", title(&class.name)))) } else { Ok(None) };
        };
        let flags = found.property.flags;
        if !is_visible(class, flags.visibility, found.property.scope, self.scope().as_ref()) {
            let word = word(flags.visibility);

            return if warns { Err(self.error(format!("Cannot access {word} property {}::${name}", title(&class.name)))) } else { Ok(None) };
        }
        if class.kind() == ClassKind::Trait {
            self.deprecate(format!(
                "Accessing static trait property {}::${name} is deprecated, it should only be accessed on a class using the trait",
                class.name
            ))?;
        }
        self.start_static(found)?;

        Ok(Some(found))
    }

    pub fn start_static(&mut self, found: &StaticProperty) -> Outcome<()> {
        if matches!(*found.state.borrow(), StaticState::Pending) {
            let value = self.default_of(&found.property)?;
            *found.state.borrow_mut() = value.map_or(StaticState::Uninitialized, |value| StaticState::Ready(cell(value)));
        }

        Ok(())
    }

    pub fn assign_static(&mut self, class: &Rc<Class>, name: &Name, value: Value) -> Outcome<Value> {
        let Some(found) = self.static_property(class, name, true)? else { return Ok(value) };
        let value = self.fit_property(&found.property, value, self.is_strict_now())?;
        let ready = match &*found.state.borrow() {
            StaticState::Ready(cell) => Some(cell.clone()),
            StaticState::Pending | StaticState::Uninitialized => None,
        };
        match ready {
            Some(ready) => return self.assign_cell(&ready, value),
            None => *found.state.borrow_mut() = StaticState::Ready(cell(value.clone())),
        }

        Ok(value)
    }
}

fn root_cell(root: Root) -> Cell {
    match root {
        Root::Cell(cell) => cell,
        Root::Temporary(value) => cell(value),
        Root::Field(..) | Root::Extra(..) => cell(Value::Null),
    }
}

fn admits_array(hint: &Type) -> bool {
    match hint {
        Type::Array | Type::Iterable | Type::Mixed => true,
        Type::Nullable(inner) => admits_array(inner),
        Type::Union(members) => members.iter().any(admits_array),
        _ => false,
    }
}

pub fn admits_null(hint: &Type) -> bool {
    match hint {
        Type::Null | Type::Mixed | Type::Nullable(_) => true,
        Type::Union(members) => members.contains(&Type::Null),
        _ => false,
    }
}
