use super::call::{Call, lossy, shown};
use interpreter::host::{Class, Machine, Method, Stop, Visibility};
use interpreter::value::{Key, Value};

pub fn checked(call: &mut Call, index: usize, value: Value, has_null: bool) -> Result<Value, Stop> {
    if call.machine.is_callable(&value)? {
        return Ok(value);
    }
    let reason = refusal(call.machine, &value)?;
    let or_null = if has_null { " or null" } else { "" };

    Err(call.argument_error("TypeError", index, &format!("must be a valid callback{or_null}, {reason}")))
}

fn refusal(machine: &mut dyn Machine, value: &Value) -> Result<String, Stop> {
    match value {
        Value::Text(name) => match lossy(name).rsplit_once("::") {
            Some(("", _)) => Ok("invalid function name".into()),
            Some((class, method)) => of_static_method(machine, class, method),
            None => Ok(format!("function \"{}\" not found or invalid function name", shown(&lossy(name)))),
        },
        Value::Array(array) if array.items.len() != 2 => Ok("array callback must have exactly two members".into()),
        Value::Array(array) => match (array.get(&Key::Int(0)), array.get(&Key::Int(1))) {
            (Some(Value::Text(class)), Some(Value::Text(method))) => of_static_method(machine, &lossy(&class), &lossy(&method)),
            (Some(Value::Object(object)), Some(Value::Text(method))) => of_method(machine, &object.class.name, &lossy(&method), true),
            (Some(Value::Text(_) | Value::Object(_)), Some(_)) => Ok("second array member is not a valid method".into()),
            (Some(_), Some(_)) => Ok("first array member is not a valid class name or object".into()),
            _ => Ok("array callback has to contain indices 0 and 1".into()),
        },
        _ => Ok("no array or string given".into()),
    }
}

fn of_static_method(machine: &mut dyn Machine, class: &str, method: &str) -> Result<String, Stop> {
    let frame = machine.frames().into_iter().next();
    let scope = frame.as_ref().and_then(|frame| frame.class.clone());
    let named = match class.to_ascii_lowercase().as_str() {
        "self" => scope.clone(),
        "static" => frame.and_then(|frame| frame.late_class),
        "parent" => match &scope {
            Some(scope) => match machine.class(scope, false)?.and_then(|class| class.parent) {
                Some(parent) => Some(parent),
                None => return Ok("cannot access \"parent\" when current class scope has no parent".into()),
            },
            None => None,
        },
        _ => {
            return match machine.class(class, false)? {
                Some(Class { name, .. }) => {
                    let has_object = has_object_of(machine, &name)?;

                    of_method(machine, &name, method, has_object)
                }
                None => Ok(format!("class \"{class}\" not found")),
            };
        }
    };

    match named {
        Some(class) => {
            let has_object = has_object_of(machine, &class)?;

            of_method(machine, &class, method, has_object)
        }
        None => Ok(format!("cannot access \"{}\" when no class scope is active", class.to_ascii_lowercase())),
    }
}

fn has_object_of(machine: &mut dyn Machine, class: &str) -> Result<bool, Stop> {
    match machine.frames().into_iter().next().and_then(|frame| frame.object) {
        Some(Value::Object(object)) => machine.is_a(&object.class.name, class),
        _ => Ok(false),
    }
}

fn of_method(machine: &mut dyn Machine, class: &str, name: &str, has_object: bool) -> Result<String, Stop> {
    if let Some((relative, name)) = name.rsplit_once("::") {
        return of_relative_method(machine, class, relative, name, has_object);
    }
    let methods = machine.methods(class)?;
    let Some(method) = methods.iter().find(|method| method.name.eq_ignore_ascii_case(name)) else {
        return Ok(format!("class {} does not have a method \"{name}\"", shown(class)));
    };
    let shown = format!("{}::{}()", shown(class), method.name);
    if method.is_abstract {
        return Ok(format!("cannot call abstract method {shown}"));
    }
    if !has_object && !method.is_static {
        return Ok(format!("non-static method {shown} cannot be called statically"));
    }
    if !is_visible(machine, method)? {
        let visibility = if method.visibility == Visibility::Protected { "protected" } else { "private" };
        return Ok(format!("cannot access {visibility} method {shown}"));
    }

    Err(Stop::Unknown(format!("the callback {shown} is refused for a reason that the library does not know")))
}

fn of_relative_method(machine: &mut dyn Machine, class: &str, relative: &str, name: &str, has_object: bool) -> Result<String, Stop> {
    let (found, refusal) = match relative.to_ascii_lowercase().as_str() {
        "self" => (Some(class.into()), String::new()),
        "parent" => {
            let parent = machine.class(class, false)?.and_then(|class| class.parent);
            (parent, "cannot access \"parent\" when current class scope has no parent".into())
        }
        "static" => {
            let late = machine.frames().into_iter().next().and_then(|frame| frame.late_class);
            (late, "cannot access \"static\" when no class scope is active".into())
        }
        _ => (machine.class(relative, false)?.map(|class| class.name), format!("class \"{relative}\" not found")),
    };
    let Some(found) = found else { return Ok(refusal) };
    if !machine.is_a(class, &found)? {
        return Ok(format!("class {} is not a subclass of {}", shown(class), shown(&found)));
    }

    of_method(machine, &found, name, has_object)
}

pub fn is_visible(machine: &mut dyn Machine, method: &Method) -> Result<bool, Stop> {
    let scope = machine.frames().into_iter().next().and_then(|frame| frame.class);

    match (&method.visibility, scope) {
        (Visibility::Public, _) => Ok(true),
        (Visibility::Private(owner), scope) => Ok(scope.is_some_and(|scope| scope == *owner)),
        (Visibility::Protected, Some(scope)) => Ok(machine.is_a(&scope, &method.class)? || machine.is_a(&method.class, &scope)?),
        (Visibility::Protected, None) => Ok(false),
    }
}
