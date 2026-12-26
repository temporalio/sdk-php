use super::filled::Filled;
use super::functions::Functions;
use super::site::Site;
use crate::flow::Tree;
use crate::graph::{Argument, Call, FunctionId, Target};
use foldhash::HashMap;
use mago_word::Word;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub struct DefaultValue {
    pub function: FunctionId,
    pub position: u32,
    pub parameter: Word,
}

pub struct FoundDefault {
    pub of: DefaultValue,
    pub sites: Vec<Site>,
    pub tree: Option<Tree>,
}

#[derive(Default)]
pub struct Defaults(HashMap<FunctionId, Vec<DefaultValue>>);

impl Defaults {
    pub fn new(
        functions: &mut Functions,
        found: Vec<FoundDefault>,
        sites: &mut Vec<Site>,
        trees: &mut Vec<(FunctionId, Tree)>,
    ) -> Self {
        let mut defaults = Self::default();
        for found in found {
            let FoundDefault {
                of,
                sites: inside,
                tree,
            } = found;
            let function = functions.add_default_value(of.function);
            trees.extend(tree.map(|tree| (function, tree)));
            defaults.add(of.function, DefaultValue { function, ..of });
            sites.extend(inside.into_iter().map(|site| {
                let is_direct = site.caller == of.function;
                let caller = if is_direct { function } else { site.caller };
                Site { caller, ..site }
            }));
        }
        defaults
    }

    pub fn add(&mut self, function: FunctionId, default: DefaultValue) {
        self.0.entry(function).or_default().push(default);
    }

    pub fn of(&self, function: FunctionId) -> &[DefaultValue] {
        self.0.get(&function).map_or(&[], Vec::as_slice)
    }

    pub fn calls(&self, call: &Call, filled: &Filled) -> Vec<Call> {
        let mut calls = self.calls_of_target(call, filled);
        calls.extend(self.call_with_given(call));
        calls
    }

    fn calls_of_target(&self, call: &Call, filled: &Filled) -> Vec<Call> {
        let functions = &call.target.functions;
        let omitted = |function: &FunctionId| {
            let defaults = self.of(*function).iter();
            defaults.filter(|default| filled.omits(default))
        };
        let positions = functions.iter().flat_map(omitted);
        let positions: BTreeSet<_> = positions.map(|default| default.position).collect();
        let calls = positions.into_iter().map(|position| {
            let default_or_function = |function: &FunctionId| {
                let default = omitted(function).find(|default| default.position == position);
                default.map_or(*function, |default| default.function)
            };
            let target = Target {
                functions: functions.iter().map(default_or_function).collect(),
                nothing: call.target.nothing || filled.can_have_more,
                ..call.target.clone()
            };
            Call {
                target,
                ..call.clone()
            }
        });
        calls.collect()
    }

    fn call_with_given(&self, call: &Call) -> Option<Call> {
        let arguments = call.arguments.iter().filter_map(|argument| {
            let given = argument.value.functions.iter();
            let defaults = given.flat_map(|function| self.of(*function));
            let functions: Vec<_> = defaults.map(|default| default.function).collect();
            (!functions.is_empty()).then(|| Argument {
                position: argument.position,
                value: Target {
                    functions,
                    ..Target::nothing()
                },
            })
        });
        let arguments: Vec<_> = arguments.collect();
        (!arguments.is_empty()).then(|| Call {
            arguments,
            ..call.clone()
        })
    }
}
