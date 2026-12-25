use super::super::functions::function;
use super::super::outcome::{Outcome, Raises};
use super::super::types::Types;
use super::{Operator, operand};
use crate::versions::Versions;
use twa_ir::effect::{Effect, Read, Throws, Writes};
use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content};

const CONSTRUCTOR: &str = "exception::__construct";

pub fn effect(operator: Operator, operands: &[Content]) -> Effect {
    match operator {
        Operator::Unmatched => raised("UnhandledMatchError"),
        Operator::NoObject => raised("Error"),
        Operator::Chain => Effect { writes: Writes::Given, ..Outcome::gives(Types::NULL).effect() },
        Operator::Clone => cloned(&operand(operands, 0)),
        Operator::Silence => Effect { reads: vec![Read::Setting], ..Outcome::gives(Types::INT).effect() },
        Operator::Restore => Effect { reads: vec![Read::Setting], ..Outcome::gives(Types::NULL).effect() },
        Operator::Throwable => throwable(operands),
        Operator::Typed | Operator::Converted => Outcome::gives(Types::MIXED).or(Raises::TYPE_ERROR | Raises::RUNS_OUTSIDE_CODE).effect(),
        Operator::Offset => {
            Outcome::raises(Raises::TYPE_ERROR).effect_with(operand(operands, 0).keep(|part| Types::of(part).is_only(Types::NOTHING | Types::SCALAR)))
        }
        Operator::Destroy => Effect::calling(Types::NULL.content(), []),
        _ => Effect::pure(operand(operands, 0)),
    }
}

fn raised(class: &str) -> Effect {
    Effect { throws: Throws::Classes(vec![class.into()]), returns: false, ..Effect::pure(Content::default()) }
}

fn throwable(operands: &[Content]) -> Effect {
    let object = instance(&operand(operands, 0));
    let given = [object.clone(), operand(operands, 1), operand(operands, 3), operand(operands, 2)];
    let made = function(CONSTRUCTOR).expect("the constructor of an exception").effect(None, &given, Versions::ALL);

    Effect { result: twa_ir::effect::Outcome::Value(object), writes: if made.writes == Writes::First { Writes::Nothing } else { made.writes }, ..made }
}

fn instance(class: &Content) -> Content {
    match class.single() {
        Some(Atom::Constant(Constant::Text(class))) => Content::instance(String::from_utf8_lossy(class).into()),
        _ => Types::OBJECT.content(),
    }
}

fn cloned(value: &Content) -> Effect {
    let objects = value.keep(|part| Types::of(part).is_only(Types::ANY_OBJECT));
    let mut result = objects.keep(|part| part.atoms().is_empty());
    for atom in objects.atoms() {
        let copy = if let Atom::Object(_, class) = atom { Content::instance(class.clone()) } else { Types::of(&Content::atom(atom.clone())).content() };
        result.join(&copy, &mut vec![]);
    }

    Outcome::raises(Raises::RUNS_OUTSIDE_CODE).effect_with(result)
}
