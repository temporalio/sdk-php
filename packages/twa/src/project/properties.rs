use super::parents::extends_itself;
use super::{Project, PropertyTable};
use crate::ast::{ClassKind, Expr, Kind as StatementKind, Node, Property, Statement};
use crate::compiler::CONSTRUCTOR;
use crate::error::{Error, Result};
use indexmap::IndexMap;
use std::rc::Rc;

impl Project {
    pub fn properties(&self, class: &str) -> Result<Vec<Property>> {
        Ok(self.property_table(class)?.values().cloned().collect())
    }

    pub fn property(&self, class: &str, name: &str) -> Result<Option<Property>> {
        Ok(self.property_table(class)?.get(name).cloned())
    }

    fn property_table(&self, class: &str) -> Result<PropertyTable> {
        if let Some(table) = self.property_tables.borrow().get(class) {
            return Ok(table.clone());
        }
        self.lineage(class)?;
        let mut table = IndexMap::new();
        self.collect_properties(class, class, &mut table)?;
        for property in self.created_properties(class)? {
            table.entry(property.name.clone()).or_insert(property);
        }
        let table = Rc::new(table);
        self.property_tables.borrow_mut().insert(class.into(), table.clone());

        Ok(table)
    }

    fn collect_properties(&self, class: &str, scope: &str, result: &mut IndexMap<String, Property>) -> Result<()> {
        let Some(found) = self.find(class)? else {
            return Ok(());
        };
        for property in found.properties.iter().filter(|property| !property.is_static) {
            match result.get(&property.name) {
                Some(other) if other.scope != scope && (other.is_private || property.is_private) => {
                    return Err(Error::at(&property.at, "Unsupported private property with the name of a property of another class of the object"));
                }
                Some(other) if property.has_hook_body && !other.is_hooked => return Err(Error::at(&property.at, "Unsupported property hook")),
                Some(_) => {}
                None => {
                    result.insert(property.name.clone(), Property { scope: scope.into(), ..property.clone() });
                }
            }
        }
        self.visit(
            class,
            || extends_itself(class),
            || {
                for parent in &found.parents {
                    let scope = if self.is_trait(parent)? { scope } else { parent };
                    self.collect_properties(parent, scope, result)?;
                }

                Ok(())
            },
        )
    }

    fn created_properties(&self, class: &str) -> Result<Vec<Property>> {
        let is_magic = self.method(class, "__set")?.is_some() || self.method(class, "__get")?.is_some();
        let is_open = self.find(class)?.is_some_and(|found| found.kind == ClassKind::Class && !found.is_readonly) && !is_magic && self.is_own(class);
        let Some(constructor) = self.method(class, CONSTRUCTOR)?.filter(|_| is_open) else { return Ok(vec![]) };
        let created = |statement: &Statement| match &statement.kind {
            StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) => match &target.node {
                Node::Property { owner, name, .. } if matches!(&owner.node, Node::Variable(owner) if owner == "this") => Some(Property {
                    at: statement.at.clone(),
                    name: name.clone(),
                    scope: class.into(),
                    attributes: vec![],
                    hint: None,
                    doc: None,
                    default: None,
                    is_public: true,
                    is_private: false,
                    is_static: false,
                    is_readonly: false,
                    is_hooked: false,
                    has_hook_body: false,
                }),
                _ => None,
            },
            _ => None,
        };

        Ok(constructor.body.iter().take_while(|statement| !matches!(statement.kind, StatementKind::Return(_))).filter_map(created).collect())
    }
}
