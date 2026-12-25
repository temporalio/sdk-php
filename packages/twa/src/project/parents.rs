use super::{BUILT_IN, Project, THROWABLE};
use crate::ast::{Class, ClassKind};
use crate::error::{Error, MAX_NESTING, Nesting, Result};
use std::rc::Rc;

impl Project {
    pub fn parent(&self, class: &str) -> Result<String> {
        for parent in &self.class(class)?.parents {
            if self.class(parent)?.kind == ClassKind::Class {
                return Ok(parent.clone());
            }
        }

        Err(Error::Project(format!("The class {class} has no parent.")))
    }

    pub fn lineage(&self, name: &str) -> Result<Vec<Rc<Class>>> {
        let mut result = vec![];
        if let Some(class) = self.find(name)? {
            result.push(class.clone());
            self.visit(
                name,
                || extends_itself(name),
                || {
                    for parent in &class.parents {
                        result.extend(self.lineage(parent)?);
                    }
                    Ok(())
                },
            )?;
        }

        Ok(result)
    }

    pub(crate) fn visit<T>(&self, key: &str, cycle: impl FnOnce() -> Error, walk: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.visiting.borrow().iter().any(|other| other.eq_ignore_ascii_case(key)) {
            return Err(cycle());
        }
        let Some(_nesting) = Nesting::enter() else {
            return Err(Error::Project(format!("The chain of classes or constants at {key} is longer than {MAX_NESTING} levels. Make the chain shorter.")));
        };
        self.visiting.borrow_mut().push(key.to_string());
        let result = walk();
        self.visiting.borrow_mut().pop();

        result
    }

    pub fn is_a(&self, name: &str, target: &str) -> Result<bool> {
        if name == target {
            return Ok(true);
        }
        if let Some((_, parent)) = BUILT_IN.iter().find(|(class, _)| *class == name) {
            return self.is_a(parent, target);
        }
        let class = self.find(name)?;
        self.visit(
            name,
            || extends_itself(name),
            || {
                for parent in class.iter().flat_map(|class| &class.parents) {
                    if self.is_a(parent, target)? {
                        return Ok(true);
                    }
                }

                Ok(false)
            },
        )
    }

    pub fn is_throwable(&self, name: &str) -> Result<bool> {
        self.is_a(name, THROWABLE)
    }
}

pub(super) fn extends_itself(class: &str) -> Error {
    Error::Project(format!("The class {class} extends itself. Remove the cycle from the parents of the class."))
}
