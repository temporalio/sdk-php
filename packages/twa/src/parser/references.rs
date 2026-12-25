use super::Lowering;
use super::source::{text, variable};
use crate::ast::{Argument, Expr, Kind, Node, Statement};
use crate::parser::members::is_public;
use mago_span::HasSpan;
use mago_syntax::cst::{self};
use std::collections::HashMap;
use std::collections::HashSet;

pub const REFERENCE_KEY: &str = "reference_";

impl Lowering<'_> {
    pub(super) fn reference_loop(&self, statement: &cst::Statement, unset: &cst::Unset) -> Option<Statement> {
        let cst::Statement::Foreach(item) = statement else { return None };
        let name = referenced_variable(item.target.value())?;
        let array = self.expression(item.expression);
        let Node::Variable(source) = &array.node else { return None };
        let is_unset = matches!(unset.values.as_slice(), [cst::Expression::Variable(cst::Variable::Direct(value))] if variable(value.name) == name);
        let mentions = |body: &[Statement], name: &str| format!("{body:?}").contains(&format!("{name:?}"));
        if !is_unset || self.tries.get() > 0 || mentions(&self.statements(item.body.statements()), source) {
            return None;
        }

        let at = self.at(statement);
        let key = Expr { at: at.clone(), node: Node::Variable(format!("{REFERENCE_KEY}{}", item.span().start.offset)) };
        let element = Node::Index { array: Box::new(array.clone()), key: Some(Box::new(key.clone())) };
        self.elements.borrow_mut().insert(name.clone(), element);
        let mut body = self.statements(item.body.statements());
        self.elements.borrow_mut().remove(&name);
        if mentions(&body, &name) {
            return None;
        }
        if let Some(target) = item.target.key() {
            let given = crate::prelude::assigned(&self.expression(target), key.node.clone(), &at);
            body.insert(0, Statement { at: at.clone(), kind: Kind::Expression(given) });
        }
        let keys = Node::Function { name: "array_keys".into(), fallback: None, arguments: vec![Argument { name: None, value: array }] };

        Some(Statement { at: at.clone(), kind: Kind::Foreach { array: Expr { at, node: keys }, key: None, value: Box::new(key), body } })
    }

    pub(super) fn with_references(&self, name: &str, mut arguments: Vec<Argument>) -> Vec<Argument> {
        let references = self.references.borrow();
        let Some(parameters) = references.get(&name.to_ascii_lowercase()) else { return arguments };
        for (position, argument) in arguments.iter_mut().enumerate() {
            let parameter = match &argument.name {
                Some(name) => parameters.iter().flatten().find(|parameter| *parameter == name),
                None => parameters.get(position).and_then(Option::as_ref),
            };
            if let (Some(parameter), Node::Variable(_)) = (parameter, &argument.value.node) {
                let variable = argument.value.clone();
                let at = variable.at.clone();
                let given = Node::Reference { variable: Box::new(variable.clone()), method: name.into(), parameter: parameter.clone() };
                argument.value = crate::prelude::assigned(&variable, given, &at);
            }
        }

        arguments
    }
}

pub(super) fn referenced_variable(target: &cst::Expression) -> Option<String> {
    match target {
        cst::Expression::UnaryPrefix(cst::UnaryPrefix {
            operator: cst::UnaryPrefixOperator::Reference(_),
            operand: cst::Expression::Variable(cst::Variable::Direct(item)),
        }) => Some(variable(item.name)),
        _ => None,
    }
}

pub(super) fn reference_parameters(members: &cst::Sequence<cst::ClassLikeMember>) -> HashMap<String, Vec<Option<String>>> {
    let methods = members.iter().filter_map(|member| match member {
        cst::ClassLikeMember::Method(method) => Some(method),
        _ => None,
    });

    methods
        .map(|method| {
            let parameters = method.parameter_list.parameters.iter();
            let names = parameters.map(|parameter| (parameter.ampersand.is_some() && parameter.ellipsis.is_none()).then(|| variable(parameter.variable.name)));
            (text(method.name.value).to_ascii_lowercase(), names.collect::<Vec<_>>())
        })
        .filter(|(_, names)| names.iter().any(Option::is_some))
        .collect()
}

pub(super) fn hidden_methods(members: &cst::Sequence<cst::ClassLikeMember>) -> HashSet<String> {
    let hidden = members.iter().filter_map(|member| match member {
        cst::ClassLikeMember::Method(method) if !is_public(&method.modifiers) => Some(text(method.name.value).to_ascii_lowercase()),
        _ => None,
    });

    hidden.collect()
}
