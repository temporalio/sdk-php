use super::Project;
use super::constants::has_late_constant;
use crate::ast::{Argument, ClassKind, Expr, Function, Hint, Node, Statement};
use crate::error::Result;
use crate::prelude::{self};
use crate::types::argument;
use std::rc::Rc;

pub struct Registration {
    pub kind: &'static str,
    pub name: Option<String>,
    pub is_dynamic: bool,
    pub handler: Option<Rc<Function>>,
}

impl Project {
    pub fn registrations(&self, class: &str) -> Result<Vec<Registration>> {
        let mut found = vec![];
        let lineage = self.lineage(class)?;
        for (owner, method) in lineage.iter().flat_map(|owner| owner.methods.iter().map(move |method| (owner, method))) {
            let scope = if owner.kind == ClassKind::Trait { class } else { &owner.name };
            calls(&method.body, &mut |name, arguments| {
                let Some((kind, is_dynamic)) = registration(name) else { return };
                let name = argument(arguments, 0, if kind == "query" { "queryType" } else { "name" }).filter(|_| !is_dynamic);
                let handler = argument(arguments, usize::from(!is_dynamic), "handler");
                found.push((
                    kind,
                    is_dynamic,
                    name.and_then(|name| self.text(name, if has_late_constant(name) { class } else { scope }).ok()),
                    handler.cloned(),
                ));
            });
        }
        let mut registrations = vec![];
        for (number, (kind, is_dynamic, name, handler)) in found.into_iter().enumerate() {
            let handler = match handler.as_ref().and_then(prelude::from_callable) {
                Some(Node::Closure(function)) => Some(Rc::new(Function { name: format!("{kind}_{number}"), ..Function::clone(&function) })),
                Some(Node::MethodReference { owner, name }) => match self.owner_class(class, &owner)? {
                    Some(owner) => self.method(&owner, &name)?,
                    None => None,
                },
                _ => None,
            };
            registrations.push(Registration { kind, name, is_dynamic, handler });
        }

        Ok(registrations)
    }

    pub(crate) fn owner_class(&self, class: &str, owner: &Expr) -> Result<Option<String>> {
        Ok(match &owner.node {
            Node::Variable(name) if name == "this" => Some(class.into()),
            Node::Property { owner, name, .. } => match self.owner_class(class, owner)? {
                Some(class) => match self.property(&class, name)?.and_then(|property| property.hint) {
                    Some(Hint::Name(name)) if self.find(&name)?.is_some() => Some(name),
                    _ => None,
                },
                None => None,
            },
            _ => None,
        })
    }
}

pub fn registration(method: &str) -> Option<(&'static str, bool)> {
    Some(match method {
        "registerSignal" => ("signal", false),
        "registerUpdate" => ("update", false),
        "registerQuery" => ("query", false),
        "registerDynamicSignal" => ("signal", true),
        "registerDynamicUpdate" => ("update", true),
        "registerDynamicQuery" => ("query", true),
        _ => return None,
    })
}

fn calls<'e>(body: &'e [Statement], visit: &mut dyn FnMut(&'e str, &'e [Argument])) {
    let mut parts = vec![];
    for statement in body {
        statement.walk(&mut |statement| statement.expressions().into_iter().for_each(|expression| expression.walk(&mut |part| parts.push(part))));
    }
    for part in parts {
        match &part.node {
            Node::StaticMethod { name, arguments, .. } | Node::Method { name, arguments, .. } => visit(name, arguments),
            Node::Closure(function) => calls(&function.body, visit),
            _ => {}
        }
    }
}
