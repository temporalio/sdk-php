use super::content::written;
use super::error_handler::can_be_set;
use super::fit::Fits;
use super::here::{Here, named};
use super::target::classes;
use super::warning::has_deprecation;
use super::{Bind, Steps};
use crate::declaration::ClassKind;
use crate::index::value::Value;
use crate::language::{self, Types};
use crate::late::ClassReference;
use twa_ir::graph::{Name, Operand, Reach};

const CLASS: &str = "class";
const CLASS_OF: &str = "get_class";
const NOT_KNOWN: &str = "a constant of a class that is not known";

impl Bind<'_> {
    pub(super) fn class_constant(&self, class: &ClassReference, name: &Operand, steps: &mut Steps<'_>) -> Operand {
        let Some(name) = steps.text(name) else {
            return steps.unknown("ClassConstantAccess", "a constant with a name that is not known", Reach::Nothing);
        };
        if name.eq_ignore_ascii_case(CLASS) {
            return class_name(class, steps);
        }
        let mut values: Vec<Value> = vec![];
        let here = self.here(steps);
        for class in self.referred(class, steps) {
            if let Some(reason) = self.obstacle(&class, &name, &here) {
                return steps.unknown("ClassConstantAccess", reason, Reach::Nothing);
            }
            if self.is_deprecated_constant(&class, &name) && can_be_set(steps) {
                return steps.unknown("ClassConstantAccess", "a deprecated constant with an error handler", Reach::Values(vec![]));
            }
            let value = self.index.constant(&class, &name);
            if !values.contains(&value) {
                values.push(value);
            }
        }

        match &values[..] {
            [value] => self.literal(value, steps),
            _ => steps.unknown("ClassConstantAccess", NOT_KNOWN, Reach::Nothing),
        }
    }

    fn is_deprecated_constant(&self, class: &str, name: &str) -> bool {
        self.index.class(class).is_ok_and(|class| class.constants.get(name).is_some_and(|constant| has_deprecation(&constant.attributes)))
    }

    fn obstacle(&self, class: &str, name: &str, here: &Here) -> Option<&'static str> {
        let class = self.index.class(class).ok()?;
        let constant = class.constants.get(name)?;
        if class.declaration.kind == ClassKind::Trait {
            return Some("a constant of a trait");
        }
        if !self.is_visible(constant.flags.visibility, &constant.scope, here) {
            return Some("a constant that is not visible here");
        }
        let hint = named(constant.hint.as_ref()?, Some(&constant.scope), Some(class.name()));
        let value = written(&self.index.constant(class.name(), name))?;

        (self.fits(&value, &hint) != Fits::Always).then_some("a constant with a value of a different type")
    }

    pub(super) fn referred(&self, class: &ClassReference, steps: &Steps<'_>) -> Vec<Name> {
        let ClassReference::Value(value) = class else { return referred_name(class, steps).into_iter().collect() };
        if let Some(name) = steps.text(value) {
            return vec![name.trim_start_matches('\\').into()];
        }
        let content = steps.content(value);

        if Types::of(&content).is_only(Types::OBJECT) { self.possible_classes(&content) } else { vec![] }
    }
}

pub(super) fn referred_name(class: &ClassReference, steps: &Steps<'_>) -> Option<Name> {
    match class {
        ClassReference::Named(name) => Some(name.clone()),
        ClassReference::Relative(relative) => steps.relative(*relative),
        ClassReference::Value(_) => None,
    }
}

fn class_name(class: &ClassReference, steps: &mut Steps<'_>) -> Operand {
    if let Some(name) = referred_name(class, steps) {
        return Operand::text(&*name);
    }
    let ClassReference::Value(value) = class else { return steps.unknown("ClassConstantAccess", NOT_KNOWN, Reach::Nothing) };
    let content = steps.content(value);
    if let ([class], true) = (&classes(&content)[..], content.classes().is_empty() && Types::of(&content).is_only(Types::OBJECT)) {
        return Operand::text(&**class);
    }
    match language::function(CLASS_OF) {
        Some(function) if Types::of(&content).is_only(Types::ANY_OBJECT) => steps.compute(function.row(), vec![value.clone()]),
        _ => steps.unknown("ClassConstantAccess", "the class of a value that can be no object", Reach::Values(vec![value.clone()])),
    }
}
