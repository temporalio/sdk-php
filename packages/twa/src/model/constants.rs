use super::Constants;
use crate::ast::{At, Expr, Function, Kind as Statement, Node, Operator, Statement as Line};
use crate::error::Result;
use crate::project::Project;
use crate::types::{Kind, Type};
use indexmap::IndexSet;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq, Hash)]
pub(super) enum Input {
    Argument(String, usize),
    Result(String),
}

pub(super) struct Scan<'a> {
    pub(super) project: &'a Project,
    pub(super) class: &'a str,
    pub(super) sites: &'a [(At, String)],
    pub(super) constants: Constants,
    variables: HashMap<String, Input>,
}

impl Scan<'_> {
    pub(super) fn method(&mut self, method: &Function) -> Result<()> {
        self.variables =
            method.parameters.iter().enumerate().map(|(index, parameter)| (parameter.name.clone(), Input::Argument(method.name.clone(), index))).collect();
        self.statements(&method.body)
    }

    pub(super) fn statements(&mut self, statements: &[Line]) -> Result<()> {
        for statement in statements {
            match &statement.kind {
                Statement::Expression(expression) | Statement::Return(Some(expression)) => self.expression(expression)?,
                Statement::If { clauses, otherwise } => {
                    for (condition, body) in clauses {
                        self.expression(condition)?;
                        self.statements(body)?;
                    }
                    self.statements(otherwise)?;
                }
                Statement::For { init, conditions, advance, body } => {
                    for expression in init.iter().chain(conditions).chain(advance) {
                        self.expression(expression)?;
                    }
                    self.statements(body)?;
                }
                Statement::DoWhile { body, condition } => {
                    self.statements(body)?;
                    self.expression(condition)?;
                }
                Statement::Foreach { array, body, .. } => {
                    self.expression(array)?;
                    self.statements(body)?;
                }
                Statement::Try { body, catches, finally } => {
                    self.statements(body)?;
                    for caught in catches {
                        self.statements(&caught.body)?;
                    }
                    if let Some(finally) = finally {
                        self.statements(finally)?;
                    }
                }
                Statement::Switch { subject, cases } => {
                    self.expression(subject)?;
                    let input = self.input(subject);
                    for case in cases {
                        if let (Some(input), Some(condition)) = (&input, &case.condition) {
                            self.record(input, condition, None, false)?;
                        }
                        self.statements(&case.body)?;
                    }
                }
                Statement::Block(body) => self.statements(body)?,
                _ => {}
            }
        }

        Ok(())
    }

    pub(super) fn expression(&mut self, expression: &Expr) -> Result<()> {
        match &expression.node {
            Node::Assign(target, value) => {
                self.expression(value)?;
                if let Node::Variable(name) = &target.node {
                    match self.input(value).filter(|input| matches!(input, Input::Result(_))) {
                        Some(input) => self.variables.insert(name.clone(), input),
                        None => self.variables.remove(name),
                    };
                }
            }
            Node::Binary(operator, left, right) => {
                self.expression(left)?;
                self.expression(right)?;
                let compared = |operator: Operator| match operator {
                    Operator::Equal | Operator::NotEqual | Operator::Identical | Operator::NotIdentical => Some(None),
                    Operator::Greater | Operator::LessOrEqual => Some(Some(1)),
                    Operator::Less | Operator::GreaterOrEqual => Some(Some(-1)),
                    _ => None,
                };
                if let Some(step) = compared(*operator) {
                    if let Some(input) = self.input(left) {
                        self.record(&input, right, step, false)?;
                    }
                    if let Some(input) = self.input(right) {
                        self.record(&input, left, step, true)?;
                    }
                }
            }
            Node::Match { subject, arms, default } => {
                self.expression(subject)?;
                let input = self.input(subject);
                for arm in arms {
                    for condition in &arm.conditions {
                        if let Some(input) = &input {
                            self.record(input, condition, None, false)?;
                        }
                    }
                    self.expression(&arm.body)?;
                }
                if let Some(default) = default {
                    self.expression(default)?;
                }
            }
            Node::Function { name, fallback, arguments } => {
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
                if let [needle, haystack, ..] = arguments.as_slice()
                    && fallback.as_deref().unwrap_or(name).eq_ignore_ascii_case("in_array")
                    && let (Some(input), Node::Array(items)) = (self.input(&needle.value), &haystack.value.node)
                {
                    for item in items.iter().flatten() {
                        self.record(&input, &item.value, None, false)?;
                    }
                }
            }
            Node::Compound(_, target, value) => {
                self.expression(target)?;
                self.expression(value)?;
            }
            Node::Not(inner) | Node::Negate(inner) | Node::Cast(_, inner) | Node::Empty(inner) | Node::Throw(inner) | Node::YieldFrom(inner) => {
                self.expression(inner)?
            }
            Node::Yield(Some(inner)) => self.expression(inner)?,
            Node::Ternary { condition, then, otherwise } => {
                self.expression(condition)?;
                self.expression(then)?;
                self.expression(otherwise)?;
            }
            Node::Method { owner, arguments, .. } => {
                self.expression(owner)?;
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
            }
            Node::StaticMethod { arguments, .. } | Node::New { arguments, .. } => {
                for argument in arguments {
                    self.expression(&argument.value)?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    pub(super) fn input(&self, expression: &Expr) -> Option<Input> {
        match &expression.node {
            Node::Variable(name) => self.variables.get(name).map(|input| match input {
                Input::Argument(method, index) => Input::Argument(method.clone(), *index),
                Input::Result(name) => Input::Result(name.clone()),
            }),
            Node::Yield(Some(call)) => {
                let names: IndexSet<&String> =
                    self.sites.iter().filter(|(at, _)| at.line == call.at.line && at.file == call.at.file).map(|(_, name)| name).collect();
                match names.into_iter().collect::<Vec<_>>().as_slice() {
                    [name] => Some(Input::Result((*name).clone())),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn record(&mut self, input: &Input, constant: &Expr, step: Option<i64>, reversed: bool) -> Result<()> {
        if !matches!(constant.node, Node::Int(_) | Node::String(_) | Node::Negate(_) | Node::ClassConstant { .. }) {
            return Ok(());
        }
        let value = self.project.evaluate(constant, self.class)?;
        let step = step.map(|step| if reversed { -step } else { step });
        let neighbour = value.as_i64().zip(step).and_then(|(value, step)| value.checked_add(step)).map(Value::from);
        let key = match input {
            Input::Argument(method, index) => Input::Argument(method.clone(), *index),
            Input::Result(name) => Input::Result(name.clone()),
        };
        let values = self.constants.entry(key).or_default();
        for value in std::iter::once(value).filter(|value| value.is_i64() || value.is_string()).chain(neighbour) {
            if !values.contains(&value) {
                values.push(value);
            }
        }

        Ok(())
    }
}

pub(super) fn with_constants(mut values: Vec<Value>, kind: &Type, constants: Option<&Vec<Value>>) -> Vec<Value> {
    let fits = |value: &Value| match kind.kind {
        Kind::Int => value.is_i64(),
        Kind::String => value.is_string(),
        _ => false,
    };
    for constant in constants.into_iter().flatten().filter(|constant| fits(constant)) {
        if !values.contains(constant) {
            values.push(constant.clone());
        }
    }

    values
}

pub(super) fn compared_constants(project: &Project, class: &str, sites: &[(At, String)]) -> Result<Constants> {
    let workflow = project.workflow(class)?;
    let handlers = std::iter::once(&workflow.handler).chain(workflow.signals.iter().chain(&workflow.updates).map(|(_, handler)| handler));
    let mut scan = Scan { project, class, sites, constants: HashMap::new(), variables: HashMap::new() };
    for handler in handlers {
        if let Some(method) = project.method(class, handler)? {
            scan.method(&method)?;
        }
    }
    for registration in project.registrations(class)?.iter() {
        if let Some(handler) = &registration.handler {
            scan.method(handler)?;
        }
    }

    Ok(scan.constants)
}
