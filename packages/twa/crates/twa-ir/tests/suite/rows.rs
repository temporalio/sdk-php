use std::rc::Rc;
use twa_ir::effect::{Effect, Outcome, Read, Throws};
use twa_ir::graph::{Constant, Meaning, Row};
use twa_ir::value::{Content, Kinds};

macro_rules! rows {
    ($($name:ident $number:literal $meaning:ident $can_throw:literal $fold:expr;)*) => {
        $(pub fn $name() -> Rc<Row> {
            Rc::new(Row { number: $number, name: stringify!($name).into(), meaning: Meaning::$meaning, fold: $fold, can_throw: $can_throw })
        })*
    };
}

rows! {
    same 0 Same false None;
    not_same 1 NotSame false None;
    less 2 Less false Some(less_fold);
    not 3 Not false None;
    truth 4 Truth false Some(truth_fold);
    list 5 List false None;
    map 6 Map false None;
    item 7 Item false None;
    add 8 Other false Some(add_fold);
    value 9 Copy false Some(value_fold);
    raw 10 Copy false None;
    is_set 11 Other false Some(is_set_fold);
    element_of 12 ElementOf false None;
    clock 13 Other false None;
    activity 14 Other false None;
    unknown 15 Other true None;
    random 16 Other false None;
    each 17 Other false None;
    channel 18 Other false None;
    send 19 Other false None;
    peek 21 Other true None;
    strict 22 Copy true Some(strict_fold);
    careful 23 Copy true Some(value_fold);
    is_int 20 Other false Some(is_int_fold);
    sort 24 Other true None;
    current 25 Other true None;
    valid 26 Other true None;
    counted 27 Other true None;
    written 28 Other true Some(value_fold);
}

fn less_fold(constants: &[Constant]) -> Option<Constant> {
    match constants {
        [Constant::Int(first), Constant::Int(second)] => Some(Constant::Bool(first < second)),
        _ => Some(Constant::Bool(false)),
    }
}

fn add_fold(constants: &[Constant]) -> Option<Constant> {
    match constants {
        [Constant::Int(first), Constant::Int(second)] => Some(Constant::Int(first.wrapping_add(*second))),
        _ => Some(Constant::Null),
    }
}

fn truth_fold(constants: &[Constant]) -> Option<Constant> {
    Some(Constant::Bool(match constants.first()? {
        Constant::Absent | Constant::Null | Constant::Bool(false) | Constant::Int(0) => false,
        Constant::Text(text) => !text.is_empty(),
        Constant::Bool(true) | Constant::Int(_) | Constant::Float(_) => true,
    }))
}

fn value_fold(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| if *constant == Constant::Absent { Constant::Null } else { constant.clone() })
}

fn strict_fold(constants: &[Constant]) -> Option<Constant> {
    constants.first().filter(|constant| **constant != Constant::Absent).cloned()
}

fn is_set_fold(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| Constant::Bool(!matches!(constant, Constant::Absent | Constant::Null)))
}

fn is_int_fold(constants: &[Constant]) -> Option<Constant> {
    constants.first().map(|constant| Constant::Bool(matches!(constant, Constant::Int(_))))
}

fn has_only(content: &Content, kinds: Kinds) -> bool {
    content.keep(|part| !part.kinds().has(kinds) && !part.atoms().iter().any(|atom| atom.kind().has(kinds))).is_nothing()
}

pub fn effect(row: &Row, operands: &[Content]) -> Effect {
    let number = Content::any_of(Kinds::INT);
    let number_or_null = {
        let mut content = number.clone();
        content.join(&Content::constant(Constant::Null), &mut vec![]);

        content
    };
    match &*row.name {
        "is_int" if operands.first().is_some_and(|content| has_only(content, Kinds::INT)) => Effect::pure(Content::constant(Constant::Bool(true))),
        "is_int" if operands.first().is_some_and(|content| has_only(content, Kinds::OBJECT)) => Effect::pure(Content::constant(Constant::Bool(false))),
        "less" | "truth" | "is_set" | "element_of" | "not" | "is_int" => Effect::pure(Content::bool()),
        "peek" => Effect::pure(Content::any_or_absent()),
        "add" => Effect::pure(number_or_null),
        "clock" => Effect { reads: vec![Read::Clock], ..Effect::pure(number) },
        "random" => Effect { reads: vec![Read::Random], ..Effect::pure(number) },
        "activity" | "channel" => Effect {
            result: Outcome::Later { class: "Promise".into(), value: Content::any() },
            sends: Some(row.name.clone()),
            throws: Throws::Any,
            ..Effect::pure(Content::any())
        },
        "each" | "valid" => Effect::calling(Content::any(), operands.iter().filter(|content| content.single().is_none_or(|atom| !atom.is_constant()))),
        "send" => Effect { sends: Some(row.name.clone()), ..Effect::pure(Content::constant(Constant::Null)) },
        _ => Effect::unknown(Content::any()),
    }
}
