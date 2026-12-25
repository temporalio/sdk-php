use super::bind::argument;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{OperationId, StubOptions, Type};
use super::{ACTIVITY_PROXY, CHILD_PROXY, Types};
use crate::api::limits::Limits;
use crate::ast::{Argument, Function, Hint};
use crate::error::Result;
use std::collections::HashMap;
use std::rc::Rc;

pub const DOCUMENTED_LISTS: [&str; 4] = ["array", "list", "non-empty-array", "non-empty-list"];

impl<'a> Types<'a> {
    pub(super) fn documented_stub(&self, method: &Function, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<Type>> {
        let mut bound = HashMap::new();
        for (template, parameter) in &method.templates {
            let position = method.parameters.iter().position(|other| other.name == *parameter);
            if let Some(value) = position.and_then(|position| argument(arguments, position, parameter))
                && let Ok(class) = self.class_text(value, environment)
            {
                bound.insert(template.clone(), class);
            }
        }

        Ok(method.doc_result.as_ref().map(|doc| self.stub(doc, &bound)).transpose()?.flatten())
    }

    pub fn documents_elements(&self, property: &crate::ast::Property) -> Result<bool> {
        let documented = property.doc.as_ref().map(|doc| self.documented_list(doc)).transpose()?;
        Ok(documented.is_some_and(|list| list.element.is_some() || list.keys.is_some()))
    }

    pub fn documented_list(&self, hint: &Hint) -> Result<Type> {
        match hint {
            Hint::Nullable(inner) => self.documented_list(inner),
            Hint::Generic(name, arguments) if DOCUMENTED_LISTS.contains(&name.as_str()) => {
                let element = arguments.last().map(|element| match element {
                    Hint::Generic(name, _) if DOCUMENTED_LISTS.contains(&name.as_str()) => self.documented_list(element),
                    _ => self.declared(Some(element)),
                });
                Ok(Type::list(element.transpose()?))
            }
            Hint::Shape(_) => self.declared(Some(hint)),
            _ => Ok(Type::list(None)),
        }
    }

    pub(super) fn stub(&self, hint: &Hint, bound: &HashMap<String, String>) -> Result<Option<Type>> {
        let class = |hint: &Hint| match hint {
            Hint::Name(name) => Some(bound.get(name).unwrap_or(name).clone()),
            _ => None,
        };
        let proxy_kind = |proxy: &str| match proxy {
            ACTIVITY_PROXY => Some(Kind::Activity),
            CHILD_PROXY => Some(Kind::Child),
            _ => None,
        };
        let (kind, class) = match hint {
            Hint::Generic(proxy, arguments) => match (proxy_kind(proxy), arguments.as_slice()) {
                (Some(kind), [argument]) => (kind, class(argument)),
                _ => return Ok(None),
            },
            Hint::Union(members) => {
                let Some(kind) = members.iter().find_map(|member| match member {
                    Hint::Name(proxy) | Hint::Generic(proxy, _) => proxy_kind(proxy),
                    _ => None,
                }) else {
                    return Ok(None);
                };
                let interface = members.iter().filter_map(class).find(|name| proxy_kind(name).is_none());
                (kind, interface)
            }
            _ => return Ok(None),
        };
        let Some(class) = class.filter(|class| self.project.exists(class).unwrap_or(false)) else {
            return Ok(None);
        };

        Ok(Some(Type {
            class: Some(class),
            options: StubOptions { id: OperationId::Foreign, is_built: true, limits: Limits::unknown(), ..StubOptions::default() },
            ..kind.into()
        }))
    }
}
