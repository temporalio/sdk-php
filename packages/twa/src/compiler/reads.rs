use super::Compiler;
use super::comparison::is_constant;
use super::order::is_write;
use crate::api::{self, getters};
use crate::ast::{Expr, Node};
use crate::error::Result;
use crate::php::facts;
use crate::routine::Frame;
use crate::types::function::is_known_function;
use crate::types::{Kind, WORKFLOW};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Reads {
    pub(super) variables: Vec<String>,
    pub(super) captured: Vec<String>,
    pub(super) properties: Vec<String>,
    pub(super) objects: bool,
    pub(super) task: bool,
    pub(super) suggests: bool,
}

impl<'a> Compiler<'a> {
    pub(super) fn reads(&self, parts: &[&Expr], frame: &Rc<Frame>) -> Result<Option<Reads>> {
        let mut reads = Reads::default();
        if let [Expr { node: Node::Property { owner, name, .. }, .. }] = parts {
            reads.suggests = api::info::is_suggestion(&self.types.of(owner, &frame.environment)?, name);
        }
        let mut pending: Vec<(&Expr, bool)> = parts.iter().map(|part| (*part, false)).collect();
        while let Some((part, is_owner)) = pending.pop() {
            if matches!(part.node, Node::Variable(_) | Node::Property { .. }) {
                let kind = self.types.of(part, &frame.environment)?;
                let is_known_object = kind.kind == Kind::Object && kind.class.as_ref().is_some_and(|class| self.project.is_own(class));
                let is_fixed = kind.kind == Kind::Throwable || api::info::is_fixed(&kind);
                if !kind.is_held() && !is_fixed && !(is_owner && is_known_object) {
                    return Ok(None);
                }
                reads.objects |= !kind.is_scalar() && !is_known_object && !is_fixed;
            }
            let is_same = match &part.node {
                Node::Variable(name) => self.reads_variable(name, frame, &mut reads),
                node if getters::is_read(node) => true,
                Node::Property { owner, name, .. } => {
                    reads.properties.push(name.clone());
                    reads.task |= api::info::changes_between_tasks(&self.types.of(owner, &frame.environment)?, name);
                    api::info::keeps_its_value(&self.types.of(owner, &frame.environment)?, name)
                        && self.types.hooked_read(&part.at, owner, name, &frame.environment)?.is_none()
                }
                Node::Method { owner, name, .. } => api::info::is_getter(&self.types.of(owner, &frame.environment)?, name),
                Node::StaticMethod { class, name, .. } => class == WORKFLOW && name == "getInfo",
                Node::Function { name, fallback, arguments } => {
                    let name = fallback.as_deref().unwrap_or(name);
                    is_known_function(name) && facts(name).has_no_effect(arguments.len())
                }
                Node::Index { key, .. } => key.as_ref().is_some_and(|key| is_constant(key)),
                Node::Interpolated(_)
                | Node::Float(_)
                | Node::Binary(..)
                | Node::Not(_)
                | Node::Cast(..)
                | Node::Empty(_)
                | Node::Isset(_)
                | Node::InstanceOf(..) => true,
                Node::Negate(_) => true,
                _ => is_constant(part),
            };
            if !is_same {
                return Ok(None);
            }
            pending.extend(part.children().into_iter().map(|child| (child, matches!(part.node, Node::Property { .. }))));
        }

        Ok(Some(reads))
    }

    fn reads_variable(&self, name: &str, frame: &Rc<Frame>, reads: &mut Reads) -> bool {
        if name == "this" && frame.environment.class == self.workflow {
            return true;
        }
        if let Some(value) = Self::binding(name, frame) {
            let is_captured = self.pure
                && value.strip_prefix("closure.").is_some_and(|value| value.chars().all(|symbol| symbol.is_ascii_alphanumeric() || "_.".contains(symbol)));
            reads.captured.push(value);
            return is_captured;
        }
        let function = &frame.environment.function;
        let is_shared = function.refers(name)
            || function.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Closure(inner) if inner.refers(name))));
        let Some(place) = self.place(name, frame).filter(|place| !is_shared && place.is_own()) else {
            return false;
        };
        reads.variables.push(place.slot);

        true
    }
}

pub(super) fn writes(expression: &Expr, variable: &str) -> bool {
    let mentions = |target: &Expr| target.any(&mut |node| matches!(node, Node::Variable(other) if other == variable));
    expression.any(&mut |node| match node {
        Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => mentions(target),
        Node::Function { arguments, .. } if is_write(node) => arguments.iter().any(|argument| mentions(&argument.value)),
        Node::Invoke { .. } => true,
        _ => false,
    })
}
