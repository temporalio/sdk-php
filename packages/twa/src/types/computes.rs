use super::environment::Environment;
use super::function::is_described_function;
use super::kind::Kind;
use super::syntax::{expressions, statements};
use super::{PROMISE, Types, WORKFLOW};
use crate::ast::{Argument, Expr, Function, Kind as StatementKind, Node};
use crate::error::Result;
use crate::lint::outside_effect;
use crate::php::facts;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Scan {
    branches: bool,
    reads_unknown_data: bool,
    pub(super) seen: Vec<*const Function>,
}

impl<'a> Types<'a> {
    pub fn guesses_in_a_method(&self, arguments: &[Argument], environment: &Rc<Environment>) -> Result<bool> {
        let mut scan = Scan::default();
        let values = arguments.iter().flat_map(|argument| nested(&argument.value));

        Ok(self.only_computes(values, environment, &mut scan)? && scan.branches && scan.reads_unknown_data)
    }

    fn only_computes<'e>(&self, expressions: impl IntoIterator<Item = &'e Expr>, environment: &Rc<Environment>, scan: &mut Scan) -> Result<bool> {
        for expression in expressions {
            let only_computes = match &expression.node {
                Node::StaticMethod { class: source, name, .. } => {
                    let class = self.static_class(source, environment)?;
                    match self.project.is_own(&class) {
                        true => self.method_only_computes(&class, self.resolved_method(source, name, environment)?, scan)?,
                        false => !matches!(class.as_str(), WORKFLOW | PROMISE),
                    }
                }
                Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(owner) if owner == "this") => {
                    self.method_only_computes(&environment.class, self.resolved_method("static", name, environment)?, scan)?
                }
                Node::Method { owner, name, .. } => match self.of(owner, environment)?.class {
                    Some(class) => self.is_setter(&class, name)?,
                    None => false,
                },
                Node::Function { name, fallback, arguments } => {
                    let is_user_function = self.project.function(&expression.at, name, fallback.as_deref()).is_err();
                    let name = fallback.as_deref().unwrap_or(name);
                    scan.reads_unknown_data |= !is_described_function(name);
                    let is_kept = |(position, argument): (usize, &Argument)| !facts(name).writes(position) || is_local(&argument.value);
                    !is_user_function
                        && facts(name).callbacks(arguments.len()).is_empty()
                        && outside_effect(name).is_none()
                        && (!facts(name).is_known() || arguments.iter().enumerate().all(is_kept))
                }
                Node::Assign(target, _) | Node::Increment { target, .. } | Node::Compound(_, target, _) => is_local(target),
                Node::Yield(_)
                | Node::YieldFrom(_)
                | Node::Throw(_)
                | Node::Closure(_)
                | Node::New { .. }
                | Node::MethodReference { .. }
                | Node::Invoke { .. }
                | Node::Reference { .. }
                | Node::Unsupported(_) => false,
                _ => true,
            };
            if !only_computes {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn method_only_computes(&self, class: &str, method: Option<Rc<Function>>, scan: &mut Scan) -> Result<bool> {
        let Some(method) = method.filter(|method| !method.is_abstract && !method.is_generator()) else { return Ok(false) };
        let key = Rc::as_ptr(&method);
        if scan.seen.contains(&key) {
            return Ok(false);
        }
        scan.seen.push(key);
        let environment = Environment::new(class, method.scope.clone(), method.clone(), HashMap::new(), None);
        for statement in statements(&method.body) {
            scan.branches |= matches!(statement.kind, StatementKind::If { .. } | StatementKind::Switch { .. } | StatementKind::Foreach { .. });
            let ends = match &statement.kind {
                StatementKind::Foreach { array, key, value, .. } => {
                    is_local(value) && key.as_ref().is_none_or(is_local) && self.of(array, &environment)?.kind != Kind::Object
                }
                StatementKind::For { .. }
                | StatementKind::DoWhile { .. }
                | StatementKind::Try { .. }
                | StatementKind::Unset(_)
                | StatementKind::Unsupported(_) => false,
                _ => true,
            };
            if !ends || !self.only_computes(expressions(statement), &environment, scan)? {
                return Ok(false);
            }
        }
        scan.seen.pop();

        Ok(true)
    }
}

pub(super) fn is_local(target: &Expr) -> bool {
    match &target.node {
        Node::Variable(name) => name != "this",
        Node::Index { array, .. } => is_local(array),
        _ => false,
    }
}

pub(super) fn nested(value: &Expr) -> Vec<&Expr> {
    let mut result = vec![];
    value.walk(&mut |expression| result.push(expression));

    result
}
