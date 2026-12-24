use super::{MethodTable, Project};
use crate::ast::{At, Class, Function, Visibility};
use crate::error::{Error, Result};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

impl Project {
    pub fn method(&self, class: &str, name: &str) -> Result<Option<Rc<Function>>> {
        Ok(self.method_table(class)?.get(&name.to_ascii_lowercase()).cloned())
    }

    fn method_table(&self, class: &str) -> Result<MethodTable> {
        if let Some(table) = self.method_tables.borrow().get(class) {
            return Ok(table.clone());
        }
        let mut table: HashMap<String, Rc<Function>> = HashMap::new();
        for class in self.lineage(class)? {
            for method in self.declared_methods(&class)? {
                let resolved = table.entry(method.name.to_ascii_lowercase()).or_insert_with(|| method.clone());
                if resolved.is_abstract && !method.is_abstract {
                    *resolved = method;
                }
            }
        }
        let table = Rc::new(table);
        self.method_tables.borrow_mut().insert(class.into(), table.clone());

        Ok(table)
    }

    fn declared_methods(&self, class: &Class) -> Result<Vec<Rc<Function>>> {
        let mut methods = class.methods.clone();
        for alias in &class.aliases {
            let sources = alias.source.iter().chain(alias.source.is_none().then_some(&class.parents).into_iter().flatten());
            for source in sources {
                if let Some(method) = self.method(source, &alias.method)? {
                    let Visibility { is_public, is_private } =
                        alias.visibility.unwrap_or(Visibility { is_public: method.is_public, is_private: method.is_private });
                    methods.push(Rc::new(Function { name: alias.name.clone(), is_public, is_private, ..(*method).clone() }));
                    break;
                }
            }
        }

        Ok(methods)
    }

    pub fn method_at(&self, at: &At, class: &str, name: &str) -> Result<Rc<Function>> {
        self.method(class, name)?.ok_or_else(|| Error::at(at, format!("The method {class}::{name}() does not exist")))
    }

    pub fn methods(&self, class: &str) -> Result<Vec<Rc<Function>>> {
        let mut result: Vec<Rc<Function>> = vec![];
        let mut names = HashSet::new();
        for method in self.lineage(class)?.iter().map(|class| self.declared_methods(class)).collect::<Result<Vec<_>>>()?.into_iter().flatten() {
            if !method.is_abstract && names.insert(method.name.to_ascii_lowercase()) {
                result.push(method.clone());
            }
        }

        Ok(result)
    }
}
