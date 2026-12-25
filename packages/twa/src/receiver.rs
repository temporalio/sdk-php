use crate::api::getters;
use crate::ast::Expr;
use crate::error::Result;
use crate::narrowing::tested_class;
use crate::types::{Environment, Kind, REJECTED_VALUE, Type, Types};
use std::rc::Rc;

const THROWABLE_METHODS: [&str; 9] =
    ["getPrevious", "getMessage", "getCode", "getEndpoint", "getService", "getOperation", "getOperationToken", "addSuppressed", "__toString"];

pub enum Member<'a> {
    Method(&'a str),
    Property(&'a str),
}

impl Types<'_> {
    pub fn receiver(&self, owner: &Expr, member: &Member, environment: &Rc<Environment>) -> Result<Type> {
        let known = self.of(owner, environment)?;
        let is_open = match member {
            Member::Method(name) => known.kind == Kind::Throwable && !is_a_failure_method(name) || self.is_untyped(&known)?,
            Member::Property(_) => known.kind == Kind::Throwable && known.class.as_deref() != Some(REJECTED_VALUE),
        };
        if !is_open {
            return Ok(known);
        }
        let mut outermost = environment;
        while let Some(parent) = &outermost.parent {
            outermost = parent;
        }
        let class = tested_class(&outermost.function, owner).or_else(|| known.class.clone().filter(|_| known.kind == Kind::Throwable));

        Ok(match class {
            Some(class) if self.has_member(&class, member)? => Type { decoded: known.decoded, ..Type::opaque(class) },
            _ => known,
        })
    }

    fn is_untyped(&self, known: &Type) -> Result<bool> {
        Ok(known.is_opaque() && known.class.as_deref() == Some("mixed") || self.is_unknown(known)?)
    }

    fn has_member(&self, class: &str, member: &Member) -> Result<bool> {
        Ok(match member {
            _ if !self.project.exists(class)? => false,
            Member::Method(name) => self.project.method(class, name)?.is_some(),
            Member::Property(name) => self.project.properties(class)?.iter().any(|property| property.name == *name),
        })
    }
}

fn is_a_failure_method(name: &str) -> bool {
    THROWABLE_METHODS.contains(&name) || getters::find(name).is_some()
}
