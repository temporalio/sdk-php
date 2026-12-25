use super::convert::{has_exact_integer, integer_of, truth_of};
use super::frame::{Frame, Held};
use super::object::{Class, ClassId, title};
use super::{Engine, Outcome};
use crate::number::{exact_text, numeric};
use crate::value::{Value, cell};
use std::rc::Rc;
use twa_php::declaration::Type;

const FIRST_MADE: u32 = 1 << 31;

#[derive(Default)]
struct Scalars {
    int: bool,
    float: bool,
    text: bool,
    bool: bool,
}

fn scalars(hint: &Type, result: &mut Scalars) {
    match hint {
        Type::Int => result.int = true,
        Type::Float => result.float = true,
        Type::Text => result.text = true,
        Type::Bool => result.bool = true,
        Type::Nullable(inner) => scalars(inner, result),
        Type::Union(members) => members.iter().for_each(|member| scalars(member, result)),
        _ => {}
    }
}

impl Engine<'_> {
    pub fn is_strict_now(&self) -> bool {
        self.stack.last().is_some_and(|activation| activation.is_strict)
    }

    pub fn fitting(&mut self, value: Value, hint: &Type, scope: ClassId, is_strict: bool) -> Outcome<Option<Value>> {
        let scope = self.classes_by_id.get(&scope).cloned();

        self.fit(value, hint, scope.as_ref(), None, is_strict)
    }

    pub fn fit(&mut self, value: Value, hint: &Type, scope: Option<&Rc<Class>>, late: Option<&Rc<Class>>, is_strict: bool) -> Outcome<Option<Value>> {
        if self.is_of(&value, hint, scope, late)? {
            return Ok(Some(value));
        }
        let mut admitted = Scalars::default();
        scalars(hint, &mut admitted);
        if let (Value::Int(number), true) = (&value, admitted.float && !admitted.int) {
            return Ok(Some(Value::Float(*number as f64)));
        }
        if is_strict {
            return Ok(None);
        }
        match &value {
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Text(_) => self.cast(&value, &admitted),
            Value::Object(object) if admitted.text && object.class.method("__tostring").is_some() => self.text_of(&value).map(|text| Some(Value::Text(text))),
            _ => Ok(None),
        }
    }

    fn cast(&mut self, value: &Value, admitted: &Scalars) -> Outcome<Option<Value>> {
        if admitted.int
            && let Some(number) = self.weak_integer(value, admitted.float)?
        {
            return Ok(Some(number));
        }
        if admitted.float {
            match value {
                Value::Text(text) => {
                    if let Some((number, false)) = numeric(text) {
                        return self.float(&number).map(|number| Some(Value::Float(number)));
                    }
                }
                value => return self.float(value).map(|number| Some(Value::Float(number))),
            }
        }
        if admitted.text {
            return self.text_of(value).map(|text| Some(Value::Text(text)));
        }

        Ok(admitted.bool.then(|| Value::Bool(truth_of(value))))
    }

    fn weak_integer(&mut self, value: &Value, admits_float: bool) -> Outcome<Option<Value>> {
        let (number, source) = match value {
            Value::Bool(value) => return Ok(Some(Value::Int(i64::from(*value)))),
            Value::Float(_) if admits_float => return Ok(None),
            Value::Float(number) => (*number, format!("float {}", exact_text(*number))),
            Value::Text(text) => match numeric(text) {
                Some((Value::Int(number), false)) => return Ok(Some(Value::Int(number))),
                Some((Value::Float(number), false)) if !admits_float => (number, format!("float-string \"{}\"", String::from_utf8_lossy(text))),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if !number.is_finite() || !(-9.223_372_036_854_776e18..9.223_372_036_854_776e18).contains(&number) {
            return Ok(None);
        }
        if !has_exact_integer(number) {
            self.deprecate(format!("Implicit conversion from {source} to int loses precision"))?;
        }

        Ok(Some(Value::Int(integer_of(number))))
    }

    pub fn is_of(&mut self, value: &Value, hint: &Type, scope: Option<&Rc<Class>>, late: Option<&Rc<Class>>) -> Outcome<bool> {
        let is_class = |class: Option<&Rc<Class>>| match (value, class) {
            (Value::Object(object), Some(class)) => object.class.is_a(class.id),
            _ => false,
        };

        Ok(match (hint, value) {
            (_, Value::Unknown(_)) | (Type::Mixed, _) => true,
            (Type::Null, Value::Null) => true,
            (Type::Bool, Value::Bool(_)) => true,
            (Type::True, Value::Bool(value)) => *value,
            (Type::False, Value::Bool(value)) => !*value,
            (Type::Int, Value::Int(_)) | (Type::Float, Value::Float(_)) | (Type::Text, Value::Text(_)) => true,
            (Type::Array | Type::Iterable, Value::Array(_)) => true,
            (Type::Iterable, Value::Object(object)) => object.class.is_named("Traversable"),
            (Type::Object, Value::Object(_)) => true,
            (Type::Callable, _) => self.is_callable_value(value)?,
            (Type::Class(name), Value::Object(object)) => {
                object.class.is_named(name) || self.classes.get(&*name.to_ascii_lowercase()).is_some_and(|class| object.class.is_a(class.id))
            }
            (Type::Scope, _) => is_class(scope),
            (Type::Parent, _) => is_class(scope.and_then(|scope| scope.parent.as_ref())),
            (Type::Late, _) => is_class(late.or(scope)),
            (Type::Nullable(inner), _) => value.is_null() || self.is_of(value, inner, scope, late)?,
            (Type::Union(members), _) => {
                for member in members {
                    if self.is_of(value, member, scope, late)? {
                        return Ok(true);
                    }
                }

                false
            }
            (Type::Intersection(members), _) => {
                for member in members {
                    if !self.is_of(value, member, scope, late)? {
                        return Ok(false);
                    }
                }

                true
            }
            _ => false,
        })
    }

    pub fn returned(&mut self, frame: &Frame, held: Held) -> Outcome<Held> {
        let Some(function) = frame.activation.function.clone() else { return Ok(held) };
        let Some(hint) = &function.signature.result else { return Ok(held) };
        let title = function_title(&function.owner, &function.name);
        if *hint == Type::Never {
            let word = if function.scope.is_some() { "method" } else { "function" };

            return Err(self.type_error(format!("{title}(): never-returning {word} must not implicitly return")));
        }
        let is_absent = matches!(held, Held::Empty) && !function.is_native;
        let value = held.value();
        let name = if is_absent { "none".into() } else { value.value_name() };
        let (scope, late) = (frame.activation.scope.clone(), frame.activation.late.clone());
        let fitted = if is_absent { None } else { self.fit(value, hint, scope.as_ref(), late.as_ref(), frame.activation.is_strict)? };
        let Some(fitted) = fitted else {
            return Err(
                self.type_error(format!("{title}(): Return value must be of type {}, {name} returned", hint_title(hint, scope.as_ref(), late.as_ref())))
            );
        };
        let Held::Cell(cell) = &held else { return Ok(Held::Value(fitted)) };
        cell.replace(fitted);

        Ok(held)
    }

    pub fn finish_return(&mut self, frame: &Frame, held: Held) -> Outcome<Held> {
        let is_own = |function: &&Rc<super::object::Function>| function.id == frame.id && !frame.routine.is_coroutine;
        let returns_reference = frame.activation.function.as_ref().filter(is_own).is_some_and(|function| function.signature.returns_reference);
        match held {
            held if frame.id.0 >= FIRST_MADE => Ok(held),
            held @ Held::Cell(_) if returns_reference => Ok(held),
            held if returns_reference => {
                self.note("Only variable references should be returned by reference")?;

                Ok(Held::Cell(cell(held.into_value())))
            }
            held => Ok(Held::Value(held.into_value())),
        }
    }
}

pub fn hint_title(hint: &Type, scope: Option<&Rc<Class>>, late: Option<&Rc<Class>>) -> String {
    hint.text(&|member| match (member, late) {
        (Type::Late, Some(late)) if scope.is_some() => Some(title(&late.name).to_owned()),
        (Type::Scope, _) => scope.map(|scope| title(&scope.name).to_owned()),
        (Type::Parent, _) => scope.and_then(|scope| scope.parent.as_ref()).map(|parent| title(&parent.name).to_owned()),
        _ => None,
    })
}

pub fn function_title(owner: &Option<crate::value::Name>, name: &str) -> String {
    match owner {
        Some(owner) => format!("{}::{name}", title(owner)),
        None => name.into(),
    }
}
