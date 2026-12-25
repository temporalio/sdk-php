use super::super::elements::{array_of, items, some_of};
use super::super::key::key;
use super::super::outcome::{Outcome, Raises};
use super::super::types::Types;
use super::{Operator, operand};
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Key};
use twa_ir::value::{Atom, Content, Kinds, Shape, Value};

const NEARLY_LAST_KEY: i64 = i64::MAX - (1 << 32);

pub fn effect(operator: Operator, operands: &[Content]) -> Effect {
    match operator {
        Operator::Count => Outcome::gives(Types::INT).effect(),
        Operator::Items => iterated(&operand(operands, 0)),
        Operator::ItemAt => Effect::pure(items(&operand(operands, 0))),
        Operator::KeyAt => Effect::pure(keys(&operand(operands, 0))),
        Operator::Map => mapped(operands),
        Operator::Spread => spread(operands),
        Operator::WithElement | Operator::WithLast => with_item(operator, operands),
        _ => {
            let mut all = Content::default();
            for operand in operands {
                all.join(operand, &mut vec![]);
            }

            Effect::pure(array_of(&all))
        }
    }
}

fn keys(source: &Content) -> Content {
    let known = source.array().filter(|shape| Types::of(source).is_only(Types::ARRAY) && !source.is_open() && shape.rest().is_none());
    let Some(shape) = known else { return Types::KEY.content() };
    let constants = shape.items().map(|(key, _)| match key {
        Key::Int(number) => Constant::Int(*number),
        Key::Text(text) => Constant::Text(text.clone()),
        Key::Content => Constant::Null,
    });

    Content::atoms_of(constants.map(Atom::Constant))
}

fn iterated(source: &Content) -> Effect {
    let mut arrays = source.keep(|part| Types::of(part).is_only(Types::ARRAY));
    let types = Types::of(source);
    if types.has(Types::ANY_OBJECT) {
        arrays.join(&array_of(&Types::MIXED.content()), &mut vec![]);
    }
    if !types.is_only(Types::ARRAY) {
        arrays.join(&array_of(&Content::default()), &mut vec![]);
    }

    let raises = if types.has(Types::OBJECT) { Raises::RUNS_OUTSIDE_CODE } else { Raises::NOTHING };

    raises.with(arrays)
}

fn mapped(operands: &[Content]) -> Effect {
    let mut shape = Shape::default();
    let mut raises = Raises::NOTHING;
    for pair in operands.as_chunks::<2>().0 {
        raises |= key_error(&pair[0]);
        shape.set(constant_key(&pair[0]).as_ref(), Value::new(pair[1].clone()), &mut vec![]);
    }

    raises.with(Content::shape(shape))
}

fn with_item(operator: Operator, operands: &[Content]) -> Effect {
    let source = operand(operands, 0);
    let (key, item) = if operator == Operator::WithElement { (Some(operand(operands, 1)), operand(operands, 2)) } else { (None, operand(operands, 1)) };
    let raises = key.as_ref().map_or_else(|| full_error(operands), key_error);
    let Some(shape) = source.array().filter(|_| Types::of(&source).is_only(Types::ARRAY) && !source.is_open()) else {
        return raises.with(some_of(&[source, array_of(&item)]));
    };
    let (mut shape, item) = (shape.clone(), Value::new(item));
    match key {
        Some(key) => shape.set(constant_key(&key).as_ref(), item, &mut vec![]),
        None => shape.push(item, &mut vec![]),
    }

    raises.with(Content::shape(shape))
}

fn key_error(key: &Content) -> Raises {
    if Types::of(key).has(Types::ARRAY | Types::ANY_OBJECT) { Raises::TYPE_ERROR } else { Raises::NOTHING }
}

fn full_error(operands: &[Content]) -> Raises {
    let array = operand(operands, 0);
    let has_free_key = operand(operands, 2) == Content::constant(Constant::Bool(true));
    let is_open = array.kinds().has(Kinds::ARRAY) || array.array().is_some_and(|shape| shape.rest().is_some());

    if has_last_key(&array) || is_open && !has_free_key { Raises::ERROR } else { Raises::NOTHING }
}

fn has_last_key(array: &Content) -> bool {
    array.array().is_some_and(|shape| shape.items().any(|(key, _)| matches!(key, Key::Int(number) if *number > NEARLY_LAST_KEY)))
}

fn constant_key(content: &Content) -> Option<Key> {
    if let Some(Atom::Constant(constant)) = content.single() { key(constant) } else { None }
}

fn spread(operands: &[Content]) -> Effect {
    let source = Types::of(&operand(operands, 1));
    let raised = if source.has(Types::OBJECT) {
        Raises::RUNS_OUTSIDE_CODE
    } else if source.is_only(Types::ARRAY) {
        full_error(operands)
    } else {
        Raises::ERROR | Raises::TYPE_ERROR
    };
    let arrays = &operands[..operands.len().min(2)];
    let result = if source.has(Types::OBJECT) { Types::ARRAY.content() } else { some_of(arrays) };

    Outcome { types: Types::ARRAY, raises: raised }.effect_with(result)
}
