use super::body::Body;
use super::reason::UNPACKED;
use crate::graph::{Argument, Target};
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_syntax::cst::{
    self, ArgumentList, NamedArgument, PartialArgument, PartialArgumentList, PositionalArgument,
};

enum Passed<'a> {
    Positional(&'a PositionalArgument<'a>),
    Named(&'a NamedArgument<'a>),
}

impl<'arena> Body<'_, 'arena> {
    pub(super) fn arguments(
        &self,
        target: &Target,
        list: &'arena ArgumentList<'arena>,
    ) -> Vec<Argument> {
        self.passed(
            target,
            list.arguments.iter().map(|argument| match argument {
                cst::Argument::Positional(argument) => Passed::Positional(argument),
                cst::Argument::Named(argument) => Passed::Named(argument),
            }),
        )
    }

    pub(super) fn arguments_of_anonymous(
        &self,
        target: &Target,
        list: &'arena PartialArgumentList<'arena>,
    ) -> Vec<Argument> {
        self.passed(
            target,
            list.arguments.iter().filter_map(|argument| match argument {
                PartialArgument::Positional(argument) => Some(Passed::Positional(argument)),
                PartialArgument::Named(argument) => Some(Passed::Named(argument)),
                _ => None,
            }),
        )
    }

    fn passed(&self, target: &Target, list: impl Iterator<Item = Passed<'arena>>) -> Vec<Argument> {
        let parameters = self.parameters(target);
        let mut arguments = vec![];
        for (index, argument) in list.enumerate() {
            match argument {
                Passed::Positional(argument) if argument.ellipsis.is_some() => {
                    let positions = index..parameters.len().max(index + 1);
                    arguments.extend(
                        positions.map(|position| given(position, Target::unknown(UNPACKED))),
                    );
                }
                Passed::Positional(argument) => {
                    let position = variadic(parameters).map_or(index, |last| last.min(index));
                    arguments.push(given(position, self.value(argument.value)));
                }
                Passed::Named(argument) => {
                    let name = argument.name.value;
                    let is_named = |parameter: &FunctionLikeParameterMetadata| {
                        parameter.name.0.as_bytes().strip_prefix(b"$") == Some(name)
                    };
                    if let Some(position) = parameters
                        .iter()
                        .position(is_named)
                        .or(variadic(parameters))
                    {
                        arguments.push(given(position, self.value(argument.value)));
                    }
                }
            }
        }
        arguments.retain(|argument| !argument.value.is_empty());
        arguments
    }

    fn parameters(&self, target: &Target) -> &[FunctionLikeParameterMetadata] {
        let name = target
            .functions
            .first()
            .and_then(|function| self.classes.functions.name_of(*function));
        let metadata = name.and_then(|name| self.classes.codebase.function_likes.get(name));
        metadata.map_or(&[], |metadata| &metadata.parameters)
    }
}

fn given(position: usize, value: Target) -> Argument {
    Argument {
        position: position as u32,
        value,
    }
}

fn variadic(parameters: &[FunctionLikeParameterMetadata]) -> Option<usize> {
    parameters
        .last()?
        .flags
        .is_variadic()
        .then(|| parameters.len() - 1)
}
