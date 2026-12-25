use twa_ir::effect::{Effect, Outcome};
use twa_ir::graph::{Constant, FunctionId, Site};
use twa_ir::value::{Atom, Content, Kinds, Shape, Value};
use twa_php::language;
use twa_php::versions::Versions;

pub fn text(text: &str) -> Content {
    Content::constant(Constant::text(text))
}

pub fn int(number: i64) -> Content {
    Content::constant(Constant::Int(number))
}

pub fn bool(value: bool) -> Content {
    Content::constant(Constant::Bool(value))
}

pub fn null() -> Content {
    Content::constant(Constant::Null)
}

pub fn any_int() -> Content {
    Content::any_of(Kinds::INT)
}

pub fn any_text() -> Content {
    Content::any_of(Kinds::TEXT)
}

pub fn closure() -> Content {
    Content::atom(Atom::Closure(site(9), FunctionId(1)))
}

pub fn object(class: &str) -> Content {
    Content::atom(Atom::Object(site(1), class.into()))
}

fn site(step: u32) -> Site {
    Site { function: FunctionId(0), block: 0, step, part: 0 }
}

pub fn list(items: impl IntoIterator<Item = Content>) -> Content {
    let mut shape = Shape::default();
    for item in items {
        shape.push(Value::new(item), &mut vec![]);
    }

    Content::shape(shape)
}

pub fn array_of(item: Content) -> Content {
    let mut shape = Shape::default();
    shape.set(None, Value::new(item), &mut vec![]);

    Content::shape(shape)
}

pub fn either(contents: impl IntoIterator<Item = Content>) -> Content {
    let mut all = Content::default();
    for content in contents {
        all.join(&content, &mut vec![]);
    }

    all
}

pub fn call(name: &str, operands: &[Content]) -> Effect {
    let (class, method) = name.split_once("::").unwrap_or(("", name));
    let function = if class.is_empty() { language::function(method) } else { language::method(class, method) };

    language::effect(&function.unwrap().row(), operands, Versions::ALL)
}

pub fn result(effect: &Effect) -> Content {
    match &effect.result {
        Outcome::Value(content) | Outcome::Later { value: content, .. } => content.clone(),
    }
}
