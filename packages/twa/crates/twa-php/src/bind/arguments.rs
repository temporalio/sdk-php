use super::here::{Here, named};
use super::target::{Target, functions};
use super::{Bind, Made, Steps};
use crate::declaration::{Parameter, Type};
use crate::language::Types;
use crate::late::Called;
use std::rc::Rc;
use twa_ir::graph::{Argument, Constant, Creation, FunctionId, Instruction, Name, Operand, Place, Reach, Slot};
use twa_ir::value::Content;
use twa_ir::values::Language;

const TAKES_VALUES: &str = "array_multisort";
const SPREAD_FOR_REFERENCE: &str = "a spread for a reference";
const WRONG_REFERENCE: &str = "a reference to a value of a different type";
const VALUE_FOR_REFERENCE: &str = "a value for a parameter that takes a reference";

pub(super) struct Taken {
    hint: Option<Type>,
    pub is_shared: bool,
}

impl Bind<'_> {
    pub(super) fn targets(&self, target: &Target, steps: &Steps<'_>) -> Vec<FunctionId> {
        match target {
            Target::Value(value) => functions(&steps.content(value)),
            Target::Methods { targets, .. } => targets.iter().map(|(_, function)| *function).collect(),
            Target::Object { constructor, .. } => constructor.iter().copied().collect(),
            Target::Native { .. }
            | Target::Library { .. }
            | Target::LibraryFunction(_)
            | Target::ObjectOfAbsent { .. }
            | Target::NoObject { .. }
            | Target::Unknown(_) => vec![],
        }
    }

    fn refused(&self, target: &Target, called: &Called, reason: &str, steps: &mut Steps<'_>) -> Operand {
        let mut values = self.reached(called, steps);
        match target {
            Target::Value(value) => values.push(value.clone()),
            Target::Methods { owner, targets } => {
                values.push(steps.emit(Instruction::New(Creation::Method { owner: owner.clone(), targets: targets.clone() })));
            }
            Target::Object { class, constructor: Some(constructor) } => {
                let owner = self.empty_object(class, steps);
                values.push(steps.emit(Instruction::New(Creation::Method { owner, targets: vec![(class.name().clone(), *constructor)] })));
            }
            _ => {}
        }
        let is_changed = |slot: &Slot| !matches!(reason, SPREAD_FOR_REFERENCE) || Types::of(&steps.content(&Operand::Slot(*slot))).has(Types::ARRAY);
        let reach = match reason {
            WRONG_REFERENCE | SPREAD_FOR_REFERENCE => {
                let slots = 0..self.routine(steps.facts.function()).slots.len();

                Reach::Places(values, slots.filter(is_changed).map(Place::slot).collect())
            }
            _ => Reach::Values(values),
        };

        steps.unknown("Argument", reason, reach)
    }

    pub(super) fn typed_arguments(
        &self,
        target: &Target,
        functions: &[FunctionId],
        called: &Called,
        here: &Here,
        steps: &mut Steps<'_>,
    ) -> Result<Called, Operand> {
        if here.signature.is_none() {
            return Ok(called.clone());
        }
        if let Target::Native { function, .. } = target
            && function.name() != TAKES_VALUES
            && called.fixed.iter().any(|position| function.parameters().get(*position).is_some_and(|own| own.is_written))
        {
            return Err(steps.unknown("Argument", VALUE_FOR_REFERENCE, Reach::Nothing));
        }
        if functions.iter().any(|function| self.refuses_names(*function, &called.arguments)) {
            return Err(steps.unknown("Argument", "a name for an argument that does not fit", Reach::Nothing));
        }
        let is_strict = here.is_strict() && !called.is_weak;
        if functions.iter().any(|function| self.changes_spread(*function, called, is_strict, steps)) {
            return Err(self.refused(target, called, "a spread for a parameter with a type", steps));
        }
        if functions.iter().any(|function| self.shares_spread(*function, &called.arguments)) {
            return Err(self.refused(target, called, SPREAD_FOR_REFERENCE, steps));
        }
        let mut typed = called.clone();
        let is_plain = |argument: &&mut Argument| !matches!(argument, Argument::Spread(_));
        for (position, argument) in typed.arguments.iter_mut().take_while(is_plain).enumerate() {
            let name = if let Argument::Named(name, _) = argument { Some(name.clone()) } else { None };
            let taken: Vec<_> = functions.iter().filter_map(|function| self.taken(*function, position, name.as_ref())).collect();
            if taken.iter().any(|taken| taken.is_shared) {
                if called.fixed.contains(&position) {
                    return Err(self.refused(target, called, VALUE_FOR_REFERENCE, steps));
                }
                let content = steps.facts.place(&Place::value(argument.operand().clone())).content;
                if taken.iter().filter_map(|taken| taken.hint.as_ref()).any(|hint| !self.fitted(&content, hint, true).is_same()) {
                    return Err(self.refused(target, called, WRONG_REFERENCE, steps));
                }
                continue;
            }
            let Some((first, others)) = taken.split_first() else { continue };
            if let Some(hint) = first.hint.as_ref().filter(|_| others.iter().all(|other| other.hint == first.hint)) {
                let value = self.typed(argument.operand(), hint, is_strict, steps);
                *argument = name.map_or_else(|| Argument::Value(value.clone()), |name| Argument::Named(name, value.clone()));
            }
        }

        Ok(typed)
    }

    fn refuses_names(&self, function: FunctionId, arguments: &[Argument]) -> bool {
        let Some(signature) = self.place_of(function).signature else { return false };
        let is_variadic = signature.parameters.last().is_some_and(|last| last.variadic);
        let mut known = vec![];
        for (count, argument) in arguments.iter().enumerate() {
            let Argument::Named(name, _) = argument else { continue };
            let position = signature.parameters.iter().position(|parameter| parameter.name == *name && !parameter.variadic);
            let plain = arguments[..count].iter().filter(|argument| matches!(argument, Argument::Value(_))).count();
            if known.contains(&name) || position.map_or(!is_variadic, |position| position < plain) {
                return true;
            }
            known.push(name);
        }

        false
    }

    fn shares_spread(&self, function: FunctionId, arguments: &[Argument]) -> bool {
        let Some(first) = arguments.iter().position(|argument| matches!(argument, Argument::Spread(_))) else { return false };
        let last = self.routine(function).parameters.len();

        (first..last).any(|position| self.taken(function, position, None).is_some_and(|taken| taken.is_shared))
    }

    fn changes_spread(&self, function: FunctionId, called: &Called, is_strict: bool, steps: &Steps<'_>) -> bool {
        let Some(first) = called.arguments.iter().position(|argument| matches!(argument, Argument::Spread(_))) else { return false };
        let Some(signature) = self.place_of(function).signature else { return false };
        let taken = (first..signature.parameters.len()).filter_map(|position| self.taken(function, position, None));
        let hints: Vec<_> = taken.filter_map(|taken| taken.hint).collect();
        let mut items = called.arguments[first..].iter().map(|argument| match argument {
            Argument::Spread(list) => item(&steps.content(list)),
            Argument::Value(value) | Argument::Named(_, value) => steps.content(value),
        });

        items.any(|item| hints.iter().any(|hint| !self.fitted(&item, hint, is_strict).is_same()))
    }

    pub(super) fn taken(&self, function: FunctionId, position: usize, name: Option<&Name>) -> Option<Taken> {
        if let Some(Made::Cases { class, .. }) = self.made.get(function) {
            return Some(Taken { hint: self.index.class(&class).ok()?.declaration.backing.clone(), is_shared: false });
        }
        let Here { scope, called, signature, .. } = self.place_of(function);
        let signature = signature?;
        let own = |(index, parameter): &(usize, &Parameter)| name.map_or(*index == position, |name| parameter.name == *name);
        let rest = signature.parameters.last().filter(|last| last.variadic);
        let parameter = signature.parameters.iter().enumerate().find(own).map(|(_, parameter)| parameter).or(rest)?;
        let hint = parameter.hint.as_ref().map(|hint| named(hint, scope.as_ref().map(Rc::as_ref), called.as_ref()));

        Some(Taken { hint, is_shared: parameter.by_reference })
    }
}

fn item(list: &Content) -> Content {
    match list.array().filter(|_| !list.is_open() && list.atoms().is_empty()) {
        Some(shape) => shape.get(None, &mut vec![]).content.without(&Constant::Absent),
        None => Content::any(),
    }
}
