use super::body::Body;
use super::callees::Callees;
use super::filled::Filled;
use super::parameter::{position, takes_a_closure, takes_a_function};
use super::reason::UNPACKED;
use super::site::Given;
use super::types::atoms;
use super::written::{Arguments, Written};
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_syntax::cst::{
    self, Expression, NamedArgument, PartialArgument, PartialArgumentList, PositionalArgument,
};
use mago_word::word;

enum Passed<'a> {
    Positional(&'a PositionalArgument<'a>),
    Named(&'a NamedArgument<'a>),
}

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn arguments(
        &self,
        target: &Callees,
        list: impl Iterator<Item = &'arena cst::Argument<'arena>>,
    ) -> Arguments {
        self.passed(
            target,
            list.map(|argument| match argument {
                cst::Argument::Positional(argument) => Passed::Positional(argument),
                cst::Argument::Named(argument) => Passed::Named(argument),
            }),
        )
    }

    pub(super) fn arguments_of_anonymous(
        &self,
        target: &Callees,
        list: &'arena PartialArgumentList<'arena>,
    ) -> Arguments {
        self.passed(
            target,
            list.arguments.iter().filter_map(|argument| match argument {
                PartialArgument::Positional(argument) => Some(Passed::Positional(argument)),
                PartialArgument::Named(argument) => Some(Passed::Named(argument)),
                _ => None,
            }),
        )
    }

    fn passed(&self, target: &Callees, list: impl Iterator<Item = Passed<'arena>>) -> Arguments {
        let parameters = self.parameters(target);
        let mut arguments = vec![];
        let mut written = Written::default();
        let mut filled = Filled::default();
        for (index, argument) in list.enumerate() {
            match argument {
                Passed::Positional(argument) if argument.ellipsis.is_some() => {
                    written.unpack_from(index);
                    filled.can_have_more = true;
                    let positions = index..parameters.len().max(index + 1);
                    arguments.extend(
                        positions.map(|position| given(position, Callees::unknown(UNPACKED))),
                    );
                }
                Passed::Positional(argument) => {
                    filled.positions += 1;
                    let position = position(parameters, index, None).unwrap_or(index);
                    arguments.push(given(
                        position,
                        self.given_value(target, position, argument.value),
                    ));
                    written.add(position, self.content(self.kind(argument.value)));
                }
                Passed::Named(argument) => {
                    filled.names.push(word(argument.name.value));
                    let name = Some(argument.name.value);
                    if let Some(position) = position(parameters, index, name) {
                        arguments.push(given(
                            position,
                            self.given_value(target, position, argument.value),
                        ));
                        written.add(position, self.content(self.kind(argument.value)));
                    }
                }
            }
        }
        arguments.retain(|argument| !argument.value.is_empty());
        Arguments {
            given: arguments,
            written,
            filled,
        }
    }

    fn given_value(
        &self,
        target: &Callees,
        position: usize,
        value: &'arena Expression<'arena>,
    ) -> Callees {
        if self.takes_only_a_closure(target, position) && !self.can_be_a_closure(value) {
            Callees::nothing()
        } else {
            self.value(value)
        }
    }

    fn takes_only_a_closure(&self, target: &Callees, position: usize) -> bool {
        let is_closed = target
            .first()
            .is_some_and(|function| self.classes.is_closed(function));
        let parameter = self.parameters(target).get(position);
        is_closed
            && parameter
                .is_some_and(|parameter| takes_a_closure(parameter) && !takes_a_function(parameter))
    }

    fn can_be_a_closure(&self, value: &'arena Expression<'arena>) -> bool {
        self.kind(value).is_none_or(|kind| {
            let mut kinds = atoms(kind).into_iter();
            kinds.any(|atomic| {
                !matches!(
                    atomic,
                    TAtomic::Scalar(_) | TAtomic::Array(_) | TAtomic::Null
                )
            })
        })
    }

    pub(super) fn parameters(&self, target: &Callees) -> &'c [FunctionLikeParameterMetadata] {
        let name = target
            .first()
            .and_then(|function| self.classes.functions.name_of(function));
        let metadata = name.and_then(|name| self.classes.codebase.function_likes.get(name));
        metadata.map_or(&[], |metadata| &metadata.parameters)
    }
}

fn given(position: usize, value: Callees) -> Given {
    Given {
        position: position as u32,
        value,
    }
}
