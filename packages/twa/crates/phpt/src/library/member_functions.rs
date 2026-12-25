use super::Entry;
use super::call::{Call, given, lossy, real_fields};
use super::callback::is_visible;
use interpreter::host::{Content, Field, Method, Stop, Visibility};
use interpreter::value::{Array, Key, Name, Slot, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("method_exists(mixed $object_or_class, string $method)", method_exists),
    ("property_exists(mixed $object_or_class, string $property)", property_exists),
    ("get_class_methods(class $object_or_class)", get_class_methods),
    ("get_class_vars(class_name $class)", get_class_vars),
    ("get_object_vars(object $object)", get_object_vars),
];

fn owner(call: &mut Call) -> Result<Option<Name>, Stop> {
    match call.value(0) {
        Value::Object(object) => Ok(Some(object.class.name.clone())),
        Value::Text(name) => Ok(call.machine.class(&lossy(&name), true)?.map(|class| class.name)),
        value => Err(call.argument_error("TypeError", 0, &format!("must be of type object|string, {} given", given(&value)))),
    }
}

fn method_exists(call: &mut Call) -> Result<Value, Stop> {
    let Some(class) = owner(call)? else { return Ok(Value::Bool(false)) };
    let name = call.string(1);
    let is_object = matches!(call.value(0), Value::Object(_));
    let is_known = |method: &Method| {
        let is_hidden = matches!(&method.visibility, Visibility::Private(owner) if *owner != class);
        method.name.eq_ignore_ascii_case(&name) && (is_object || !is_hidden)
    };
    let is_invoke = &*class == "Closure" && name.eq_ignore_ascii_case("__invoke");

    Ok(Value::Bool(is_invoke || call.machine.methods(&class)?.iter().any(is_known)))
}

fn property_exists(call: &mut Call) -> Result<Value, Stop> {
    let Some(class) = owner(call)? else { return Ok(Value::Bool(false)) };
    let name = Key::Text(call.bytes(1));
    let is_hidden = |field: &Field| matches!(&field.visibility, Visibility::Private(owner) if *owner != class);
    if call.machine.properties(&class)?.iter().any(|field| field.name.bytes() == name.bytes() && !is_hidden(field)) {
        return Ok(Value::Bool(true));
    }
    let Value::Object(object) = call.value(0) else { return Ok(Value::Bool(false)) };
    let scope = scope(call);
    let is_reached = |field: &Field| match &field.visibility {
        Visibility::Public => true,
        Visibility::Protected => false,
        Visibility::Private(owner) => scope.as_ref() == Some(owner) && matches!(field.content, Content::Slot(_)),
    };

    Ok(Value::Bool(call.machine.object(&object)?.fields.iter().any(|field| field.name.bytes() == name.bytes() && is_reached(field))))
}

fn get_class_methods(call: &mut Call) -> Result<Value, Stop> {
    let mut names = Array::default();
    for method in call.machine.methods(&call.string(0))? {
        if is_visible(call.machine, &method)? {
            names.push(Slot::Value(Value::from(&*method.name)));
        }
    }

    Ok(names.into())
}

fn get_class_vars(call: &mut Call) -> Result<Value, Stop> {
    let class = call.string(0);
    let fields = call.machine.properties(&class)?;

    visible(call, &class, fields, true)
}

fn get_object_vars(call: &mut Call) -> Result<Value, Stop> {
    let Value::Object(object) = call.value(0) else { unreachable!("the type of the argument is checked") };
    let fields = real_fields(call.machine.object(&object)?);
    let scope = scope(call);
    let is_own = |field: &Field| matches!(&field.visibility, Visibility::Private(owner) if scope.as_ref() == Some(owner));
    let own: Vec<_> = fields.iter().filter(|field| is_own(field)).map(|field| field.name.bytes()).collect();
    let fields = fields.into_iter().filter(|field| is_own(field) || !own.contains(&field.name.bytes())).collect();

    visible(call, &object.class.name, fields, false)
}

fn scope(call: &mut Call) -> Option<Name> {
    call.machine.frames().into_iter().next().and_then(|frame| frame.class)
}

fn is_related(call: &mut Call, scope: &str, class: &str, property: &Key) -> Result<bool, Stop> {
    let mut owner = Name::from(class);
    while let Some(parent) = call.machine.class(&owner, false)?.and_then(|class| class.parent) {
        let is_inherited = |field: &Field| field.name.bytes() == property.bytes() && !matches!(field.visibility, Visibility::Private(_));
        if !call.machine.properties(&parent)?.iter().any(is_inherited) {
            break;
        }
        owner = parent;
    }

    Ok(call.machine.is_a(scope, &owner)? || call.machine.is_a(&owner, scope)?)
}

fn visible(call: &mut Call, class: &str, fields: Vec<Field>, has_uninitialized: bool) -> Result<Value, Stop> {
    let scope = scope(call);
    let mut result = Array::default();
    for field in fields {
        let is_visible = match &field.visibility {
            Visibility::Public => true,
            Visibility::Protected => match &scope {
                Some(scope) => is_related(call, scope, class, &field.name)?,
                None => false,
            },
            Visibility::Private(owner) => scope.as_ref() == Some(owner),
        };
        let slot = match field.content {
            Content::Slot(slot) => slot,
            Content::Uninitialized(_) if has_uninitialized => Slot::Value(Value::Null),
            Content::Uninitialized(_) | Content::Virtual => continue,
        };
        if is_visible {
            result.insert(Key::text(&field.name.bytes()), slot);
        }
    }

    Ok(result.into())
}
