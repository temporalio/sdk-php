use super::Lowering;
use super::named_values::named_values;
use super::source::{text, variable};
use super::unpacked_lists::unpacked_lists;
use crate::ast::{Parameter, Statement};
use mago_syntax::cst::{self};
use std::collections::HashMap;

impl Lowering<'_> {
    pub(super) fn parameters(&self, list: &cst::FunctionLikeParameterList) -> Vec<Parameter> {
        list.parameters
            .iter()
            .map(|parameter| Parameter {
                at: self.at(parameter),
                name: variable(parameter.variable.name),
                hint: parameter.hint.as_ref().map(|hint| self.hint(hint)),
                default: parameter.default_value.as_ref().map(|default| self.expression(default.value)),
                variadic: parameter.ellipsis.is_some(),
                by_reference: parameter.ampersand.is_some(),
                promoted: !parameter.modifiers.is_empty(),
                element_of: None,
            })
            .collect()
    }

    pub(super) fn body(&self, statements: &[cst::Statement], parameters: &[Parameter]) -> Vec<Statement> {
        let outer = (self.unpacked.take(), self.named.take(), self.has_unknown_name.take());
        let mut body = self.statements(statements);
        let lists = unpacked_lists(&body, parameters);
        let named = if self.has_unknown_name.get() { named_values(&body, parameters, &self.texts.borrow()) } else { HashMap::new() };
        if !lists.is_empty() || !named.is_empty() {
            *self.unpacked.borrow_mut() = lists;
            *self.named.borrow_mut() = named;
            body = self.statements(statements);
        }
        *self.unpacked.borrow_mut() = outer.0;
        *self.named.borrow_mut() = outer.1;
        self.has_unknown_name.set(outer.2);

        body
    }

    pub(super) fn closure_body(&self, closure: &cst::Closure) -> Vec<Statement> {
        let captured: Vec<String> = closure.use_clause.iter().flat_map(|clause| clause.variables.iter()).map(|item| variable(item.variable.name)).collect();
        let outer = self.statics.borrow().clone();
        self.statics.borrow_mut().retain(|name| captured.contains(name));
        let body = self.body(closure.body.statements.as_slice(), &self.parameters(&closure.parameter_list));
        *self.statics.borrow_mut() = outer;

        body
    }

    pub(super) fn function_name(&self, function: &cst::Function) -> String {
        text(self.names.get(&function.name)).trim_start_matches('\\').to_ascii_lowercase()
    }

    pub(super) fn conditional_functions(&self, statements: &[cst::Statement], names: &mut Vec<String>) {
        for statement in statements {
            match statement {
                cst::Statement::Block(block) => self.conditional_functions(block.statements.as_slice(), names),
                cst::Statement::Function(function) => names.push(self.function_name(function)),
                _ => {}
            }
        }
    }
}
