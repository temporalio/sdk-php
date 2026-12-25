use super::declared::constant_type;
use super::kind::Kind;
use super::shape::{Type, settled};
use super::{CONTEXT, DEFERRED, HEADER, NEXUS_HANDLE, SCOPE, TIME_CLASSES, Types, UNTYPED, VALUES, VALUES_INTERFACE};
use crate::api::{self};
use crate::ast::Expr;
use crate::error::Result;
use crate::php::is_php_data;
use crate::project::attribute;

const COMMANDS: [&str; 11] = [
    "Temporal\\Internal\\Workflow\\Proxy",
    "Temporal\\Workflow\\ActivityStubInterface",
    "Temporal\\Workflow\\ChildWorkflowStubInterface",
    "Temporal\\Workflow\\ExternalWorkflowStubInterface",
    "Temporal\\Workflow\\NexusServiceStubInterface",
    NEXUS_HANDLE,
    "React\\Promise\\PromiseInterface",
    DEFERRED,
    SCOPE,
    "Generator",
    "Traversable",
];
const STUBS: [&str; 2] = ["Temporal\\Activity\\ActivityInterface", "Temporal\\Workflow\\WorkflowInterface"];

impl<'a> Types<'a> {
    pub fn is_awaitable(&self, kind: &Type) -> Result<bool> {
        let Some(class) = kind.class.as_deref().filter(|class| *class != UNTYPED) else { return Ok(true) };

        Ok(!VALUES.contains(&class) && !TIME_CLASSES.contains(&class) && !self.project.is_a(class, "DateTimeInterface")?)
    }

    pub fn has_unknown_count(&self, kind: &Type) -> Result<bool> {
        Ok(match (kind.kind, kind.class.as_deref()) {
            _ if kind.nullable => false,
            (Kind::Mixed, class) => class.is_none(),
            (Kind::Object, Some(class)) => self.is_passive(class, "count", &mut vec![])?,
            (Kind::Opaque, Some(class)) if self.project.is_own(class) => self.is_passive(class, "count", &mut vec![])?,
            (Kind::Opaque, class) => class.is_none_or(|class| matches!(class, "array" | "mixed") || !VALUES.contains(&class)),
            _ => false,
        })
    }

    pub fn is_value(&self, kind: &Type) -> Result<bool> {
        match (kind.kind, &kind.element) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null | Kind::Object, _) | (Kind::Array, None) => Ok(true),
            (Kind::Array, Some(element)) => self.is_value(element),
            (Kind::Opaque, _) => self.is_data(kind),
            _ => Ok(false),
        }
    }

    pub fn is_unknown_data(&self, kind: &Type) -> Result<bool> {
        Ok(kind.is_opaque() && self.is_data(kind)?)
    }

    pub fn is_unknown(&self, kind: &Type) -> Result<bool> {
        Ok(kind.is_opaque() && !self.is_data(kind)?)
    }

    pub fn unknown_element(&self, list: &Type) -> Result<Option<Type>> {
        if list.kind != Kind::Opaque {
            return Ok(None);
        }
        if let Some(class) = list.class.as_ref().filter(|class| self.project.is_own(class))
            && !self.is_passive(class, "getIterator", &mut vec![])?
        {
            return Ok(None);
        }
        if let Some(element) = &list.element {
            return Ok(Some((**element).clone()));
        }

        Ok(Some(Type { decoded: list.decoded, ..if self.is_data(list)? { Type::opaque(UNTYPED) } else { Kind::Opaque.into() } }))
    }

    pub(super) fn is_data(&self, kind: &Type) -> Result<bool> {
        if let (Kind::Array, Some(element)) = (kind.kind, &kind.element) {
            return self.is_data(element);
        }
        let Some(class) = kind.class.as_deref().filter(|_| kind.kind == Kind::Opaque) else {
            return Ok(false);
        };
        if VALUES.contains(&class) || [HEADER, CONTEXT, VALUES_INTERFACE, api::info::TYPED_ATTRIBUTES].contains(&class) {
            return Ok(true);
        }
        for command in COMMANDS {
            if self.project.is_a(class, command)? {
                return Ok(false);
            }
        }
        let lineage = self.project.lineage(class)?;
        let is_stub = STUBS.iter().any(|name| attribute(lineage.iter().map(|class| &class.attributes), name).is_some());

        Ok(!is_stub && (self.project.exists(class)? || TIME_CLASSES.contains(&class) || is_php_data(class)))
    }

    pub fn is_foreign_data(&self, kind: &Type) -> Result<bool> {
        Ok(match (kind.kind, &kind.element, kind.class.as_deref()) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null | Kind::Enum | Kind::Throwable | Kind::Never, ..) | (Kind::Array, None, _) => true,
            (Kind::Mixed, _, class) => class == Some("float"),
            (Kind::Array, Some(element), _) => {
                for (_, item) in kind.keys.iter().flat_map(|keys| keys.iter()) {
                    if !self.is_foreign_data(item)? {
                        return Ok(false);
                    }
                }
                kind.keys.is_some() || self.is_foreign_data(element)?
            }
            _ => self.is_data(kind)?,
        })
    }

    pub fn is_unknown_constant(&self, expression: &Expr, scope: &str) -> bool {
        constant_type(self.project.evaluate(expression, scope)).is_ok_and(|kind| kind.is_opaque())
    }

    pub fn gives_promises_or_values(&self, list: &Type) -> Result<bool> {
        let gives = |item: &Type| Ok(item.is(&[Kind::Promise, Kind::Scope]) || self.is_value(item)?);
        match &list.keys {
            Some(items) => items.iter().try_fold(true, |known, (_, item)| Ok(known && gives(item)?)),
            None => gives(&list.element_or_mixed()),
        }
    }
}

pub fn is_null_test(left: &Type, right: &Type) -> bool {
    left.kind == Kind::Null && right.tells_null() || right.kind == Kind::Null && left.tells_null()
}

pub fn settled_item(list: &Type) -> Type {
    let element = list.element_or_mixed();
    match &list.keys {
        Some(items) if element.kind == Kind::Ambiguous && element.element.is_none() || element.is_opaque() || element.nullable => {
            items.iter().fold(Kind::Never.into(), |joined: Type, (_, item)| {
                let value = settled(item.clone());
                joined.join(if item.nullable { value.or_null() } else { value })
            })
        }
        _ => settled(element),
    }
}

pub fn can_be_array(kind: &Type) -> bool {
    kind.kind == Kind::Opaque && matches!(kind.class.as_deref(), None | Some("array" | UNTYPED))
}
