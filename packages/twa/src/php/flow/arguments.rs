use super::references::Shared;
use super::{NO_PLACE, Reader};
use crate::flow::{Action, Argument as Given, Call, Element, Step, Value};
use crate::php::parameter::position;
use mago_span::Span;
use mago_syntax::cst::{Argument, ArgumentList, Expression, PartialArgument, PartialArgumentList};

pub struct Passed<'arena> {
    pub name: Option<&'arena [u8]>,
    pub value: &'arena Expression<'arena>,
    pub is_unpacked: bool,
}

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn call_at(
        &mut self,
        at: Span,
        site: Option<u32>,
        object: Option<Value>,
        passed: Vec<Passed<'arena>>,
    ) -> Value {
        let Some(site) = site else {
            for passed in passed {
                self.value(passed.value);
            }
            self.step(&at, Action::NotKnown(NO_PLACE));
            return Value::NotKnown;
        };
        let target = &self.sites.site(site).target;
        let parameters = self.body.parameters(target);
        let conversions = passed.iter();
        let conversions = conversions.flat_map(|passed| self.sites.take_before(passed.value, site));
        let conversions = conversions.collect();
        let mut arguments = vec![];
        let mut shared = vec![];
        for (index, passed) in passed.into_iter().enumerate() {
            let value = self.value(passed.value);
            let position = position(parameters, index, passed.name).unwrap_or(index);
            let parameter = parameters.get(position);
            if parameter.is_some_and(|parameter| parameter.flags.is_by_reference()) {
                shared.push(Shared {
                    position,
                    value: value.clone(),
                });
            }
            arguments.push(Given {
                position: position as u32,
                value: if passed.is_unpacked {
                    Element::Each(value)
                } else {
                    Element::One(value)
                },
            });
        }
        self.calls(conversions);
        let line = self.sites.site(site).line;
        let after = self.after_references(line, target, shared, &arguments);
        let action = Action::Call(Call {
            site,
            object,
            arguments,
        });
        self.steps.push(Step { line, action });
        self.steps.extend(after);
        Value::Call(site)
    }
}

pub fn passed<'arena>(list: &'arena ArgumentList<'arena>) -> Vec<Passed<'arena>> {
    let passed = list.arguments.iter().map(|argument| Passed {
        name: match argument {
            Argument::Named(argument) => Some(argument.name.value),
            Argument::Positional(_) => None,
        },
        value: argument.value(),
        is_unpacked: argument.is_unpacked(),
    });
    passed.collect()
}

pub fn passed_in_part<'arena>(list: &'arena PartialArgumentList<'arena>) -> Vec<Passed<'arena>> {
    let passed = list.arguments.iter().filter_map(|argument| match argument {
        PartialArgument::Positional(argument) => Some(Passed {
            name: None,
            value: argument.value,
            is_unpacked: argument.ellipsis.is_some(),
        }),
        PartialArgument::Named(argument) => Some(Passed {
            name: Some(argument.name.value),
            value: argument.value,
            is_unpacked: false,
        }),
        _ => None,
    });
    passed.collect()
}
