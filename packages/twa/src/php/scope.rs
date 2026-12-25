use super::targets::targets;
use crate::graph::{FunctionId, ParameterId};
use foldhash::HashMap;
use mago_syntax::cst::{Expression, FunctionLikeParameterList, Variable};

pub struct Scope<'a> {
    pub function: FunctionId,
    parameters: HashMap<&'a [u8], ParameterId>,
    statics: HashMap<&'a [u8], FunctionId>,
}

impl<'a> Scope<'a> {
    pub fn new(function: FunctionId) -> Self {
        Self {
            function,
            parameters: HashMap::default(),
            statics: HashMap::default(),
        }
    }

    pub fn with_captured(mut self, outer: &Self, captured: impl Fn(&[u8]) -> bool) -> Self {
        let parameters = outer.parameters.iter().filter(|(name, _)| captured(name));
        self.parameters
            .extend(parameters.map(|(name, parameter)| (*name, *parameter)));
        self
    }

    pub fn with_statics_of(mut self, outer: &Self) -> Self {
        self.statics.clone_from(&outer.statics);
        self
    }

    pub fn with_parameters(mut self, list: &'a FunctionLikeParameterList<'a>) -> Self {
        for (position, parameter) in list.parameters.iter().enumerate() {
            let id = ParameterId {
                function: self.function,
                position: position as u32,
            };
            self.parameters.insert(parameter.variable.name, id);
            self.statics.remove(parameter.variable.name);
        }
        self
    }

    pub fn parameter(&self, expression: &Expression) -> Option<ParameterId> {
        match expression {
            Expression::Variable(Variable::Direct(variable)) => {
                self.parameters.get(variable.name).copied()
            }
            _ => None,
        }
    }

    pub fn overwrite(&mut self, expression: &Expression) {
        for target in targets(expression) {
            if let Expression::Variable(Variable::Direct(variable)) = target {
                self.parameters.remove(variable.name);
            }
        }
    }

    pub fn declare_static(&mut self, name: &'a [u8]) {
        self.statics.insert(name, self.function);
    }

    pub fn function_of_static(&self, name: &[u8]) -> Option<FunctionId> {
        self.statics.get(name).copied()
    }
}
