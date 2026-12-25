use crate::graph::{FunctionId, ParameterId};
use foldhash::HashMap;
use mago_syntax::cst::{ArrayElement, Expression, FunctionLikeParameterList, Variable};

pub struct Scope<'a> {
    pub function: FunctionId,
    parameters: HashMap<&'a [u8], ParameterId>,
}

impl<'a> Scope<'a> {
    pub fn new(function: FunctionId) -> Self {
        Self {
            function,
            parameters: HashMap::default(),
        }
    }

    pub fn with_captured(mut self, outer: &Self, captured: impl Fn(&[u8]) -> bool) -> Self {
        let parameters = outer.parameters.iter().filter(|(name, _)| captured(name));
        self.parameters
            .extend(parameters.map(|(name, parameter)| (*name, *parameter)));
        self
    }

    pub fn with_parameters(mut self, list: &'a FunctionLikeParameterList<'a>) -> Self {
        for (position, parameter) in list.parameters.iter().enumerate() {
            let id = ParameterId {
                function: self.function,
                position: position as u32,
            };
            self.parameters.insert(parameter.variable.name, id);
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
        match expression.unparenthesized() {
            Expression::Variable(Variable::Direct(variable)) => {
                self.parameters.remove(variable.name);
            }
            Expression::Array(array) => array
                .elements
                .iter()
                .for_each(|element| self.overwrite_element(element)),
            Expression::List(list) => list
                .elements
                .iter()
                .for_each(|element| self.overwrite_element(element)),
            _ => {}
        }
    }

    fn overwrite_element(&mut self, element: &ArrayElement) {
        match element {
            ArrayElement::KeyValue(pair) => self.overwrite(pair.value),
            ArrayElement::Value(value) => self.overwrite(value.value),
            _ => {}
        }
    }
}
