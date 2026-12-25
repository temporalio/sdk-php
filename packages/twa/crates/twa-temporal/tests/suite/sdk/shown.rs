use twa_ir::graph::{Constant, Key};
use twa_ir::value::{Atom, Content, Kinds, Shape};

const KINDS: [(Kinds, &str); 6] =
    [(Kinds::INT, "int"), (Kinds::FLOAT, "float"), (Kinds::TEXT, "string"), (Kinds::ARRAY, "array"), (Kinds::OBJECT, "object"), (Kinds::FUNCTION, "callable")];

pub fn shown(content: &Content) -> String {
    if content.kinds() == Kinds::ALL {
        return "mixed".into();
    }
    let kinds = KINDS.iter().filter(|(kind, _)| content.kinds().has(*kind)).map(|(_, name)| name.to_string());
    let classes = content.classes().iter().map(ToString::to_string);
    let parts: Vec<_> = content.atoms().iter().map(atom).chain(classes).chain(kinds).chain(content.array().map(array)).collect();

    parts.join("|")
}

fn atom(atom: &Atom) -> String {
    match atom {
        Atom::Constant(own) => constant(own),
        Atom::Object(_, class) => format!("new {class}"),
        Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) => "function".into(),
        Atom::Coroutine(_) => "coroutine".into(),
        Atom::Cell(_) => "reference".into(),
    }
}

fn constant(constant: &Constant) -> String {
    match constant {
        Constant::Absent => "absent".into(),
        Constant::Null => "null".into(),
        Constant::Bool(value) => value.to_string(),
        Constant::Int(value) => value.to_string(),
        Constant::Float(value) => format!("{:?}", value.0),
        Constant::Text(text) => format!("'{}'", String::from_utf8_lossy(text)),
    }
}

fn array(shape: &Shape) -> String {
    let is_list = shape.items().zip(0..).all(|((key, _), position)| *key == Key::Int(position));
    let item = |(key, value): (&Key, &twa_ir::value::Value)| match key {
        _ if is_list => shown(&value.content),
        Key::Int(key) => format!("{key} => {}", shown(&value.content)),
        Key::Text(key) => format!("'{}' => {}", String::from_utf8_lossy(key), shown(&value.content)),
        Key::Content => format!("content => {}", shown(&value.content)),
    };
    let rest = shape.rest().map(|value| format!("...{}", shown(&value.content)));

    format!("[{}]", shape.items().map(item).chain(rest).collect::<Vec<_>>().join(", "))
}
