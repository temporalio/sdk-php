use super::Lowering;
use super::source::text;
use crate::ast::{Argument, Attribute};
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn attributes(&self, lists: &cst::Sequence<cst::AttributeList>) -> Vec<Attribute> {
        lists
            .iter()
            .flat_map(|list| list.attributes.iter())
            .map(|attribute| Attribute {
                name: self.class_name(&attribute.name),
                arguments: attribute.argument_list.iter().flat_map(|list| list.arguments.iter()).filter_map(|argument| self.partial(argument)).collect(),
            })
            .collect()
    }

    fn partial(&self, argument: &cst::PartialArgument) -> Option<Argument> {
        match argument {
            cst::PartialArgument::Positional(argument) => Some(Argument { name: None, value: self.expression(argument.value) }),
            cst::PartialArgument::Named(argument) => Some(Argument { name: Some(text(argument.name.value)), value: self.expression(argument.value) }),
            _ => None,
        }
    }
}
