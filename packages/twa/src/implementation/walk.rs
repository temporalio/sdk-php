use super::application_failure::ApplicationFailure;
use super::{FinalFailure, Thrown};
use crate::ast::{Argument, At, Expr, Kind, Node, Statement};
use crate::compiler::{CONSTRUCTOR, place};
use crate::error::Result;
use crate::project::{Project, short_name};
use std::collections::{BTreeSet, HashSet};

const ACTIVITY: &str = "Temporal\\Activity";
const COMPLETES_ELSEWHERE: &str = "doNotCompleteOnReturn";
const FINAL_FAILURES: [&str; 2] = ["Temporal\\Exception\\Failure\\TerminatedFailure", "Temporal\\Exception\\Failure\\TimeoutFailure"];

#[derive(Clone, Copy)]
struct Scope<'a> {
    class: &'a str,
    declaring: &'a str,
    is_caught: bool,
}

pub(super) struct Walk<'p> {
    project: &'p Project,
    visited: HashSet<(String, String, bool)>,
    is_thrown: bool,
    unknown: Option<String>,
    types: BTreeSet<String>,
}

impl<'p> Walk<'p> {
    pub fn of(project: &'p Project, class: &str, method: &str) -> Result<Thrown> {
        let mut walk = Self { project, visited: HashSet::new(), is_thrown: false, unknown: None, types: BTreeSet::new() };
        let function = project.method(class, method)?;
        if let Some(function) = function {
            walk.body(&function.body, Scope { class, declaring: &function.scope, is_caught: false })?;
        }
        let final_failure = match walk.unknown {
            _ if walk.is_thrown => FinalFailure::Thrown,
            Some(reason) => FinalFailure::Unknown(reason),
            None => FinalFailure::Never,
        };

        Ok(Thrown { final_failure, types: walk.types })
    }

    fn body(&mut self, statements: &[Statement], scope: Scope) -> Result<()> {
        statements.iter().try_for_each(|statement| self.statement(statement, scope))
    }

    fn statement(&mut self, statement: &Statement, scope: Scope) -> Result<()> {
        match &statement.kind {
            Kind::Try { body, catches, finally } => {
                self.body(body, Scope { is_caught: scope.is_caught || !catches.is_empty(), ..scope })?;
                catches.iter().try_for_each(|catch| self.body(&catch.body, scope))?;

                finally.iter().try_for_each(|finally| self.body(finally, scope))
            }
            Kind::Unsupported(_) => {
                self.unread("the code", &statement.at);

                Ok(())
            }
            _ => {
                statement.expressions().into_iter().try_for_each(|expression| self.expression(expression, scope))?;

                statement.bodies().into_iter().try_for_each(|body| self.body(body, scope))
            }
        }
    }

    fn expression(&mut self, expression: &Expr, scope: Scope) -> Result<()> {
        let at = &expression.at;
        match &expression.node {
            Node::New { class, arguments } => self.created(class, arguments, scope, at)?,
            Node::Closure(function) => self.body(&function.body, Scope { is_caught: true, ..scope })?,
            Node::Method { owner, name, .. } | Node::MethodReference { owner, name } => {
                let class = match &owner.node {
                    Node::New { class, .. } => Some(self.resolved(class, scope)?),
                    _ => self.project.owner_class(scope.class, owner)?,
                };
                self.call(class.as_deref(), name, scope, at)?;
            }
            Node::StaticMethod { class, name, .. } if !(class == "parent" && name == CONSTRUCTOR) => {
                let class = self.resolved(class, scope)?;
                if class != ACTIVITY || name == COMPLETES_ELSEWHERE {
                    self.call(Some(&class), name, scope, at)?;
                }
            }
            Node::Function { name, fallback, .. } if self.project.function(at, name, fallback.as_deref()).is_err() => {
                self.unread(&format!("the code of {}()", short_name(name)), at);
            }
            Node::Invoke { .. } | Node::Unsupported(_) => self.unread("the code", at),
            Node::Throw(thrown) if matches!(thrown.node, Node::Property { .. } | Node::StaticProperty { .. } | Node::Index { .. }) => {
                self.unread("the exception", at);
            }
            _ => {}
        }

        expression.children().into_iter().try_for_each(|child| self.expression(child, scope))
    }

    fn created(&mut self, class: &str, arguments: &[Argument], scope: Scope, at: &At) -> Result<()> {
        let class = self.resolved(class, scope)?;
        let Some(failure) = ApplicationFailure::of(self.project, &class, arguments, scope.declaring)? else {
            for other in FINAL_FAILURES {
                if self.project.is_a(&class, other)? {
                    self.doubt(format!("the code in {} throws a {}", place(at), short_name(&class)));
                }
            }
            if self.project.is_throwable(&class)? && !scope.is_caught {
                self.types.insert(class);
            } else if self.project.is_own(&class) && self.project.method(&class, CONSTRUCTOR)?.is_some() {
                self.call(Some(&class), CONSTRUCTOR, scope, at)?;
            }
            return Ok(());
        };
        if !scope.is_caught {
            self.types.extend(failure.kind);
        }
        match failure.is_final {
            Some(false) => {}
            Some(true) if scope.is_caught => self.doubt(format!("a catch can take the failure of {}", place(at))),
            Some(true) => self.is_thrown = true,
            None => self.doubt(format!("the tool does not know the value of nonRetryable in {}", place(at))),
        }

        Ok(())
    }

    fn call(&mut self, class: Option<&str>, name: &str, scope: Scope, at: &At) -> Result<()> {
        let called = match class.filter(|class| self.project.is_own(class)) {
            Some(class) => self.project.method(class, name)?.filter(|method| !method.is_abstract).map(|method| (class, method)),
            None => None,
        };
        let Some((class, method)) = called else {
            self.unread(&format!("the code of {name}()"), at);
            return Ok(());
        };
        if self.visited.insert((class.into(), method.name.clone(), scope.is_caught)) {
            self.body(&method.body, Scope { class, declaring: &method.scope, ..scope })?;
        }

        Ok(())
    }

    fn resolved(&self, class: &str, scope: Scope) -> Result<String> {
        Ok(match class {
            "self" => scope.declaring.into(),
            "static" => scope.class.into(),
            "parent" => self.project.parent(scope.declaring)?,
            named => named.into(),
        })
    }

    fn unread(&mut self, what: &str, at: &At) {
        self.doubt(format!("the tool does not read {what} in {}", place(at)));
    }

    fn doubt(&mut self, reason: String) {
        self.unknown.get_or_insert(reason);
    }
}
