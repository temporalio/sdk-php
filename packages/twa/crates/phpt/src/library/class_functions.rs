use super::Entry;
use super::call::{Call, shown};
use interpreter::host::{Kind, Level, Stop};
use interpreter::value::Value;

pub const FUNCTIONS: &[Entry] = &[
    ("get_class(object $object = UNKNOWN)", get_class),
    ("get_parent_class(class $object_or_class = UNKNOWN)", get_parent_class),
    ("get_called_class()", get_called_class),
    ("class_exists(string $class, bool $autoload = true)", |call| exists(call, &[Kind::Class, Kind::Enum])),
    ("interface_exists(string $interface, bool $autoload = true)", |call| exists(call, &[Kind::Interface])),
    ("class_alias(string $class, string $alias, bool $autoload = true)", class_alias),
];

const FATAL: i64 = 256;
const RESERVED: [&str; 15] =
    ["bool", "false", "float", "int", "null", "parent", "self", "static", "string", "true", "void", "never", "iterable", "object", "mixed"];

fn scope(call: &mut Call) -> Option<Value> {
    let frame = call.machine.frames().into_iter().next()?;

    frame.class.map(|class| Value::from(&*class))
}

fn get_class(call: &mut Call) -> Result<Value, Stop> {
    if let Value::Object(object) = call.value(0) {
        return Ok(Value::from(&*object.class.name));
    }
    let Some(class) = scope(call) else {
        return Err(call.machine.raise("Error", "get_class() without arguments must be called from within a class"));
    };
    call.machine.notice(Level::Deprecated, "Calling get_class() without arguments is deprecated")?;

    Ok(class)
}

fn get_parent_class(call: &mut Call) -> Result<Value, Stop> {
    if !call.is_given(0) {
        call.machine.notice(Level::Deprecated, "Calling get_parent_class() without arguments is deprecated")?;
        let Some(class) = scope(call) else { return Ok(Value::Bool(false)) };
        call.arguments.push(Some(class));
    }
    let class = call.string(0);
    let parent = call.machine.class(&class, true)?.and_then(|class| class.parent);

    Ok(parent.map_or(Value::Bool(false), |parent| Value::from(&*parent)))
}

fn get_called_class(call: &mut Call) -> Result<Value, Stop> {
    match call.machine.frames().into_iter().next().and_then(|frame| frame.late_class) {
        Some(class) => Ok(Value::from(&*class)),
        None => Err(call.machine.raise("Error", "get_called_class() must be called from within a class")),
    }
}

fn exists(call: &mut Call, kinds: &[Kind]) -> Result<Value, Stop> {
    let name = call.string(0);
    let class = call.machine.class(name.strip_prefix('\\').unwrap_or(&name), call.flag(1) != Some(false))?;

    Ok(Value::Bool(class.is_some_and(|class| kinds.contains(&class.kind))))
}

fn class_alias(call: &mut Call) -> Result<Value, Stop> {
    let (name, alias) = (call.string(0), call.string(1));
    let Some(class) = call.machine.class(&name, call.flag(2) != Some(false))? else {
        call.machine.notice(Level::Warning, &format!("Class \"{name}\" not found"))?;
        return Ok(Value::Bool(false));
    };
    let last = alias.rsplit('\\').next().unwrap_or_default().to_ascii_lowercase();
    if RESERVED.contains(&last.as_str()) {
        call.machine.trigger(FATAL, &format!("Cannot use \"{last}\" as a class alias as it is reserved"))?;
    }
    if last == "_" {
        call.machine.notice(Level::Deprecated, "Using \"_\" as a class alias is deprecated since 8.4")?;
    }
    if call.machine.alias(&class.name, &alias)? {
        return Ok(Value::Bool(true));
    }
    let kind = match class.kind {
        Kind::Class => "class",
        Kind::Interface => "interface",
        Kind::Trait => "trait",
        Kind::Enum => "enum",
    };
    let place = class.place.map(|(file, line)| format!(" (previously declared in {file}:{line})")).unwrap_or_default();
    call.machine.notice(Level::Warning, &format!("Cannot redeclare {kind} {}{place}", shown(&alias)))?;

    Ok(Value::Bool(false))
}
