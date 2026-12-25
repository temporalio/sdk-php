use super::Lowering;
use super::named_values::named_values;
use super::source::{text, variable};
use super::unpacked_lists::unpacked_lists;
use crate::ast::Argument;
use crate::ast::Expr;
use crate::ast::Node;
use crate::ast::Operator;
use crate::ast::{Parameter, Statement};
use crate::callable_place::Caller;
use crate::callable_place::ClassPlaces;
use crate::callable_place::OWN;
use crate::callable_place::Places;
use crate::callable_place::only_caller;
use crate::types::is_relative;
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
        let callers = self.callers.borrow().clone();
        self.callers.borrow_mut().retain(|name, _| name.starts_with(OWN));
        let mut body = self.statements(statements);
        let lists = unpacked_lists(&body, parameters);
        let named = if self.has_unknown_name.get() { named_values(&body, parameters, &self.texts.borrow()) } else { HashMap::new() };
        let called = self.called_variables(&body, &named);
        if !lists.is_empty() || !named.is_empty() || !called.is_empty() {
            self.callers.borrow_mut().extend(called);
            *self.unpacked.borrow_mut() = lists;
            *self.named.borrow_mut() = named;
            body = self.statements(statements);
        }
        *self.callers.borrow_mut() = callers;
        *self.unpacked.borrow_mut() = outer.0;
        *self.named.borrow_mut() = outer.1;
        self.has_unknown_name.set(outer.2);

        body
    }

    fn called_variables(&self, body: &[Statement], named: &HashMap<String, Vec<Expr>>) -> HashMap<String, Caller> {
        let places = Places::of(body);
        let variables = places.names().filter(|name| !name.starts_with(OWN) && !named.contains_key(*name));
        let class = ClassPlaces::known(&self.callers.borrow());

        variables.filter_map(|name| Some((name.clone(), only_caller(name, &places, &class)?))).collect()
    }

    pub(super) fn callbacks(&self, method: &str, arguments: Vec<Argument>) -> Vec<Argument> {
        crate::prelude::callbacks(method, arguments, |value| self.is_hidden(value))
    }

    pub(super) fn is_hidden(&self, value: &Expr) -> bool {
        let name = match &value.node {
            Node::Binary(Operator::Coalesce, given, otherwise) => return self.is_hidden(given) || self.is_hidden(otherwise),
            Node::Array(_) | Node::String(_) => match crate::prelude::applied(value, vec![]) {
                Some(Node::StaticMethod { class, name, .. }) if is_relative(&class) || class == self.hidden.borrow().0 => name,
                Some(Node::Method { owner, name, .. }) if matches!(&owner.node, Node::Variable(this) if this == "this") => name,
                _ => return false,
            },
            _ => return false,
        };

        self.hidden.borrow().1.contains(&name.to_ascii_lowercase())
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
