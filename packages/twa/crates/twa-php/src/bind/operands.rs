use super::call::plain;
use super::{Bind, Steps};
use crate::declaration::Type;
use crate::index::class::Method;
use crate::index::scope::Scope;
use crate::language::{self, Mode, Operator};
use twa_ir::graph::{Argument, FunctionId, Instruction, Key, Link, Operand, Place};
use twa_ir::value::{Atom, Shape};

impl Bind<'_> {
    pub(super) fn declared_operands(&self, function: FunctionId, scope: &Scope, arguments: &[Argument], steps: &mut Steps<'_>) -> Option<Vec<Operand>> {
        let function = self.index.routine(function);
        let mut operands = vec![];
        for (position, (parameter, declared)) in function.routine.parameters.iter().zip(&function.signature.parameters).enumerate() {
            if parameter.is_variadic {
                operands.push(rest(arguments.get(position..).unwrap_or_default(), steps)?);
                break;
            }
            operands.push(match given(arguments, position, &declared.name)? {
                Some(value) if declared.hint.as_ref().is_some_and(Type::is_callable) => self.known_callable(value, steps).unwrap_or_else(|| value.clone()),
                Some(value) => value.clone(),
                None => self.literal(&self.index.typed_value(parameter.default?, declared.hint.as_ref(), scope), steps),
            });
        }

        Some(operands)
    }

    pub fn default_operand(&self, method: &Method, position: usize, steps: &mut Steps<'_>) -> Option<Operand> {
        let default = self.index.routine(method.function).routine.parameters.get(position)?.default?;

        Some(self.literal(&self.index.typed_value(default, method.signature.parameters.get(position)?.hint.as_ref(), &method.scope), steps))
    }
}

pub(super) fn opened(arguments: &[Argument], is_shared: impl Fn(usize) -> bool, steps: &mut Steps<'_>) -> Vec<Argument> {
    let mut opened = vec![];
    for argument in arguments {
        let first = opened.len();
        let content = steps.content(argument.operand());
        let is_cell = |position: usize| content.array().is_some_and(|shape| has_only_cells(shape, position));
        match length_of_list(argument, steps).filter(|length| (0..*length).all(|position| !is_shared(first + position) || is_cell(position))) {
            Some(length) => {
                for position in 0..length {
                    let place = Place::value(argument.operand().clone()).with(Link::Index(Operand::int(position as i64)));
                    let load = if is_shared(first + position) { Instruction::Refer(place) } else { Instruction::Load(place, Mode::Value.row()) };
                    opened.push(Argument::Value(steps.emit(load)));
                }
            }
            None => opened.push(argument.clone()),
        }
    }

    opened
}

fn has_only_cells(shape: &Shape, position: usize) -> bool {
    let item = shape.get(Some(&Key::Int(position as i64)), &mut vec![]).content;

    !item.is_open() && !item.atoms().is_empty() && item.atoms().iter().all(|atom| matches!(atom, Atom::Cell(_)))
}

fn length_of_list(argument: &Argument, steps: &Steps<'_>) -> Option<usize> {
    let Argument::Spread(list) = argument else { return None };
    let content = steps.content(list);
    let length = language::exact_count(&content)?;
    let shape = content.array().filter(|shape| shape.is_in_order())?;

    (0..length).all(|position| shape.items().any(|(key, _)| *key == Key::Int(position))).then_some(usize::try_from(length).ok()?)
}

pub(super) fn given<'a>(arguments: &'a [Argument], position: usize, name: &str) -> Option<Option<&'a Operand>> {
    for (index, argument) in arguments.iter().enumerate() {
        match argument {
            Argument::Spread(_) if index <= position => return None,
            Argument::Named(own, value) if **own == *name => return Some(Some(value)),
            Argument::Value(value) if index == position => return Some(Some(value)),
            Argument::Spread(_) | Argument::Named(..) | Argument::Value(_) => {}
        }
    }

    Some(None)
}

fn rest(arguments: &[Argument], steps: &mut Steps<'_>) -> Option<Operand> {
    if let [Argument::Spread(list)] = arguments {
        return Some(list.clone());
    }

    Some(steps.operator(Operator::Array, plain(arguments)?))
}
