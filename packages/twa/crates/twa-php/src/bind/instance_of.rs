use super::class_constant::referred_name;
use super::target::classes;
use super::{Bind, Steps};
use crate::declaration::ClassKind;
use crate::language::{Operator, Types};
use crate::late::ClassReference;
use twa_ir::graph::{Constant, Name, Operand, Reach, Row};
use twa_ir::value::{Atom, Classes, Content, Kinds};

const IS_A: &str = "is_a";
const EXISTENCE: [(&str, &[ClassKind]); 4] = [
    ("class_exists", &[ClassKind::Class, ClassKind::Enum]),
    ("interface_exists", &[ClassKind::Interface]),
    ("trait_exists", &[ClassKind::Trait]),
    ("enum_exists", &[ClassKind::Enum]),
];

impl Bind<'_> {
    pub(super) fn instance_of(&self, value: &Operand, classes: &[ClassReference], steps: &mut Steps<'_>) -> Operand {
        let mut operands = vec![value.clone()];
        for class in classes {
            match self.instance_class(class, steps) {
                Some(class) => operands.push(class),
                None => return steps.unknown("Instanceof", "a value that names no class", Reach::Nothing),
            }
        }

        steps.operator(Operator::InstanceOf, operands)
    }

    fn instance_class(&self, class: &ClassReference, steps: &Steps<'_>) -> Option<Operand> {
        if let Some(name) = referred_name(class, steps) {
            return Some(Operand::text(&*name));
        }
        let ClassReference::Value(value) = class else { return None };
        if let Some(name) = steps.text(value) {
            return Some(Operand::text(name.trim_start_matches('\\')));
        }
        let content = steps.content(value);
        match &classes(&content)[..] {
            [class] if Types::of(&content).is_only(Types::OBJECT) && content.classes().is_empty() => Some(Operand::text(&**class)),
            _ => Types::of(&content).is_only(Types::TEXT | Types::ANY_OBJECT).then(|| value.clone()),
        }
    }

    pub(super) fn instance_answer(&self, row: &Row, operands: &[Content]) -> Option<Content> {
        (Operator::of(row) == Some(Operator::InstanceOf)).then(|| self.answer(operands))
    }

    pub(super) fn class_answer(&self, row: &Row, operands: &[Content]) -> Option<Content> {
        let (IS_A, [value, class, others @ ..]) = (&*row.name, operands) else { return None };
        let Some(name) = super::text(value) else {
            return (!Types::of(value).has(Types::TEXT)).then(|| self.answer(&operands[..2]));
        };
        let takes_names = others.first().is_some_and(|other| Types::of(other) == Types::TRUE);
        let class = super::text(class)?;
        if !takes_names || self.index.class(&name).is_err() {
            return None;
        }

        Some(Content::constant(Constant::Bool(self.is_a(name.trim_start_matches('\\'), class.trim_start_matches('\\')))))
    }

    pub(super) fn existence(&self, row: &Row, operands: &[Content]) -> Option<Content> {
        let (_, kinds) = EXISTENCE.iter().find(|(name, _)| **name == *row.name)?;
        let (name, others) = operands.split_first()?;
        let name = super::text(name)?;
        let class = self.index.class(&name).ok().filter(|_| self.index.is_always_found(&name))?;
        let is_loading = others.iter().all(|loads| Types::of(loads).is_only(Types::TRUE | Types::ABSENT));

        is_loading.then(|| Content::constant(Constant::Bool(kinds.contains(&class.declaration.kind))))
    }

    fn answer(&self, operands: &[Content]) -> Content {
        let Some((value, classes)) = operands.split_first() else { return Content::bool() };
        let Some(wanted) = named(classes) else { return Content::bool() };
        let is_wanted = |class: &str| wanted.iter().any(|wanted| self.is_a(class, wanted));
        let mut answers: Vec<bool> = vec![];
        for atom in value.atoms() {
            match atom {
                Atom::Object(_, class) => answers.push(is_wanted(class)),
                Atom::Constant(_) => answers.push(false),
                Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) => answers.push(is_wanted("Closure")),
                Atom::Coroutine(_) => answers.push(is_wanted("Generator")),
                Atom::Cell(_) => return Content::bool(),
            }
        }
        for class in value.classes() {
            if is_wanted(class) {
                answers.push(true);
            } else {
                answers.extend([true, false]);
            }
        }
        if value.kinds().has(Kinds::OBJECT) {
            answers.extend([true, false]);
        }
        if value.kinds().has(Kinds::FUNCTION) {
            answers.push(is_wanted("Closure"));
        }
        if !(value.kinds() & !(Kinds::OBJECT | Kinds::FUNCTION)).is_empty() || value.array().is_some() {
            answers.push(false);
        }

        Content::atoms_of(answers.into_iter().map(|answer| Atom::Constant(Constant::Bool(answer))))
    }
}

pub(super) fn named(classes: &[Content]) -> Option<Vec<Name>> {
    let name = |class: &Content| match class.single() {
        Some(Atom::Constant(Constant::Text(text))) => Some(String::from_utf8_lossy(text).into()),
        _ => None,
    };

    classes.iter().map(name).collect()
}
