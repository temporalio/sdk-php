use super::language::Language;
use crate::effect::Effect;
use crate::graph::{Constant, Meaning, Row};
use crate::value::{Atom, Content, Kinds};

const COMBINATIONS: usize = 64;

pub(super) enum Verdict {
    Known(Content),
    Effect(Effect),
}

pub(super) fn evaluate<L: Language>(language: &L, row: &Row, operands: &[Content]) -> Verdict {
    if let Some(content) = built_in(language, row, operands).or_else(|| folded(row, operands)) {
        return Verdict::Known(content);
    }

    Verdict::Effect(language.effect(row, operands))
}

pub(super) fn changed(row: &Row, constant: &Constant) -> Option<Constant> {
    match row.fold {
        Some(fold) => fold(std::slice::from_ref(constant)),
        None => Some(constant.clone()),
    }
}

pub(super) fn copied(row: &Row, content: &Content) -> Content {
    if content.constants().all(|constant| changed(row, constant).as_ref() == Some(constant)) {
        return content.clone();
    }
    let mut copied = content.split(Atom::is_constant).1;
    copied.join(&Content::atoms_of(content.constants().filter_map(|constant| changed(row, constant)).map(Atom::Constant)), &mut vec![]);

    copied
}

fn built_in<L: Language>(language: &L, row: &Row, operands: &[Content]) -> Option<Content> {
    match (row.meaning, operands) {
        (Meaning::Same, [first, second]) => Some(same(language, first, second)),
        (Meaning::NotSame, [first, second]) => negated(&same(language, first, second)),
        (Meaning::Not, [content]) => negated(content),
        _ => None,
    }
}

fn truth(constant: &Constant) -> Option<bool> {
    match constant {
        Constant::Bool(value) => Some(*value),
        _ => None,
    }
}

fn negated(content: &Content) -> Option<Content> {
    if content.is_open() || content.array().is_some() || content.constants().count() != content.atoms().len() {
        return None;
    }
    let atoms: Option<Vec<_>> = content.constants().map(|constant| Some(Atom::Constant(Constant::Bool(!truth(constant)?)))).collect();

    atoms.map(Content::atoms_of)
}

fn same<L: Language>(language: &L, first: &Content, second: &Content) -> Content {
    if has_floats(first) && has_floats(second) {
        return Content::bool();
    }
    match (first.single(), second.single()) {
        (Some(Atom::Constant(first)), Some(Atom::Constant(second))) => Content::constant(Constant::Bool(first == second)),
        (Some(Atom::Object(first, class)), Some(Atom::Object(second, _))) if first == second && language.is_single(class) => {
            Content::constant(Constant::Bool(true))
        }
        _ if first.meet(second, language).is_nothing() => Content::constant(Constant::Bool(false)),
        _ => Content::bool(),
    }
}

pub(super) fn has_floats(content: &Content) -> bool {
    content.kinds().has(Kinds::FLOAT) || content.constants().any(|constant| matches!(constant, Constant::Float(_)))
}

fn folded(row: &Row, operands: &[Content]) -> Option<Content> {
    let fold = row.fold?;
    let mut combinations: Vec<Vec<Constant>> = vec![vec![]];
    for content in operands {
        let constants: Vec<_> = content.constants().cloned().collect();
        let is_closed = !content.is_open() && content.array().is_none() && constants.len() == content.atoms().len();
        if !is_closed || combinations.len() * constants.len() > COMBINATIONS {
            return None;
        }
        let extended = |head: &Vec<Constant>| constants.iter().map(|constant| head.iter().cloned().chain([constant.clone()]).collect()).collect::<Vec<_>>();
        combinations = combinations.iter().flat_map(extended).collect();
    }
    let mut content = Content::default();
    for constants in combinations {
        content.join(&Content::constant(fold(&constants)?), &mut vec![]);
    }

    Some(content)
}
