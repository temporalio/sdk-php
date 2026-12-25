use super::{MethodTable, Project};
use crate::ast::{At, Class, Function, Node, Statement, Visibility};
use crate::error::{Error, Result};
use indexmap::IndexMap;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Methods {
    visible: IndexMap<String, Rc<Function>>,
    hidden: Vec<Rc<Function>>,
}

impl Project {
    pub fn method(&self, class: &str, name: &str) -> Result<Option<Rc<Function>>> {
        Ok(self.method_table(class)?.visible.get(&name.to_ascii_lowercase()).cloned())
    }

    fn method_table(&self, class: &str) -> Result<MethodTable> {
        if let Some(table) = self.method_tables.borrow().get(class) {
            return Ok(table.clone());
        }
        self.lineage(class)?;
        let mut table = Methods::default();
        if let Some(found) = self.find(class)? {
            for method in self.declared_methods(&found)? {
                table.visible.entry(method.name.to_ascii_lowercase()).or_insert(method);
            }
            for parent in &found.parents {
                let inherited = self.method_table(parent)?;
                let is_trait = self.is_trait(parent)?;
                for (name, method) in &inherited.visible {
                    let method = if is_trait { Rc::new(Function { scope: found.name.clone(), ..(**method).clone() }) } else { method.clone() };
                    match table.visible.get(name) {
                        Some(known) if method.is_abstract || !known.is_abstract => table.hidden.extend((!is_trait).then_some(method)),
                        _ => {
                            table.visible.shift_remove(name);
                            table.visible.insert(name.clone(), method);
                        }
                    }
                }
                table.hidden.extend(inherited.hidden.iter().cloned());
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
                    methods.push(Rc::new(Function { name: alias.name.clone(), scope: class.name.clone(), is_public, is_private, ..(*method).clone() }));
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
        let table = self.method_table(class)?;

        let methods = || table.visible.values().chain(&table.hidden);
        let is_reachable = |method: &&Rc<Function>| method.is_private || methods().any(|caller| calls_parent(&caller.body, &method.name));
        let hidden = table.hidden.iter().filter(is_reachable);

        Ok(table.visible.values().chain(hidden).filter(|method| !method.is_abstract).cloned().collect())
    }
}

fn calls_parent(body: &[Statement], method: &str) -> bool {
    body.iter().any(|statement| {
        statement.any(&mut |node| match node {
            Node::StaticMethod { class, name, .. } => class == "parent" && name.eq_ignore_ascii_case(method),
            Node::Closure(inner) => calls_parent(&inner.body, method),
            _ => false,
        })
    })
}
