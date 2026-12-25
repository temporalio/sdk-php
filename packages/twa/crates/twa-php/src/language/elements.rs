use super::types::Types;
use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content, Kinds, Shape, Value};

pub fn holds_objects(content: &Content) -> bool {
    content.kinds().has(Kinds::ARRAY) || content.array().is_some_and(|shape| shape.values().any(|value| leaks(&value.content)))
}

pub fn holds(content: &Content, types: Types) -> bool {
    let is_open = content.kinds().has(Kinds::ARRAY) || Types::of(content).has(Types::ANY_OBJECT | types) || content.has_cells();

    is_open || content.array().is_some_and(|shape| shape.values().any(|value| holds(&value.content, types)))
}

pub fn leaks(content: &Content) -> bool {
    Types::of(content).has(Types::ANY_OBJECT) || content.has_cells() || holds_objects(content)
}

pub fn has_handles(content: &Content) -> bool {
    let has_own = content.atoms().iter().any(|atom| !atom.is_constant());

    has_own || content.array().is_some_and(|shape| shape.values().any(|value| has_handles(&value.content)))
}

pub fn is_open_inside(content: &Content) -> bool {
    let is_open = [Kinds::ARRAY, Kinds::OBJECT, Kinds::FUNCTION].into_iter().any(|kind| content.kinds().has(kind));

    is_open || content.array().is_some_and(|shape| shape.values().any(|value| is_open_inside(&value.content)))
}

pub fn items(content: &Content) -> Content {
    let mut all = Content::default();
    if content.kinds().has(Kinds::ARRAY) || Types::of(content).has(Types::ANY_OBJECT) {
        all.join(&Types::MIXED.content(), &mut vec![]);
    }
    for value in content.array().into_iter().flat_map(Shape::values) {
        all.join(&value.content, &mut vec![]);
    }

    if all.has_cells() {
        all = Types::MIXED.content();
    }

    all.without(&Constant::Absent)
}

pub fn array_of(item: &Content) -> Content {
    let mut shape = Shape::default();
    if !item.is_nothing() {
        shape.set(None, Value::new(item.clone()), &mut vec![]);
    }

    Content::shape(shape)
}

pub fn some_of(arrays: &[Content]) -> Content {
    let mut all = Content::default();
    for array in arrays {
        all.join(&items(array), &mut vec![]);
    }

    array_of(&all)
}

pub fn is_never_empty(content: &Content) -> bool {
    let is_present = |(_, value): (_, &Value)| !Types::of(&value.content).has(Types::ABSENT) && !value.content.has_cells();

    Types::of(content).is_only(Types::ARRAY) && content.array().is_some_and(|shape| shape.items().any(is_present)) && !content.kinds().has(Kinds::ARRAY)
}

pub fn exact_count(content: &Content) -> Option<i64> {
    if !Types::of(content).is_only(Types::ARRAY) || content.kinds().has(Kinds::ARRAY) {
        return None;
    }
    let shape = content.array()?;
    let is_absent = |value: &Value| value.content.single().is_some_and(|atom| *atom == Atom::Constant(Constant::Absent));
    let is_present = |value: &Value| !Types::of(&value.content).has(Types::ABSENT);
    let is_exact = shape.rest().is_none_or(is_absent) && shape.items().all(|(_, value)| is_absent(value) || is_present(value));

    is_exact.then(|| shape.items().filter(|(_, value)| !is_absent(value)).count() as i64)
}
