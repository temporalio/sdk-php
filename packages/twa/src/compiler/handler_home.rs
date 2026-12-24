use super::registrations::Registered;
use super::{Compiler, Creation, unsupported};
use crate::ast::{Argument, At, Expr, Function, Kind as StatementKind, Node, Statement};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Environment, Kind};
use std::rc::Rc;

const UNBOUND: &str = "the text of the error for a handler that PHP cannot bind to the workflow";

#[derive(Clone)]
pub(super) struct Home {
    pub class: String,
    pub scope: String,
    pub has_owner: bool,
}

pub(super) struct Method {
    pub function: Rc<Function>,
    pub home: Home,
    pub owner: Option<String>,
}

impl Compiler<'_> {
    pub(super) fn workflow_home(&self) -> Home {
        Home { class: self.workflow.clone(), scope: self.workflow.clone(), has_owner: false }
    }

    pub(super) fn closure_home(&self, is_dynamic: bool, creator: &Frame) -> Home {
        let environment = &creator.environment;
        if is_dynamic { Home { class: environment.class.clone(), scope: environment.scope.clone(), has_owner: false } } else { self.workflow_home() }
    }

    pub(super) fn handler_method(&mut self, owner: &Expr, name: &str, is_dynamic: bool, frame: &Rc<Frame>, at: &At) -> Result<Method> {
        let kind = self.types.of(owner, &frame.environment)?;
        let Some(class) = kind.class.clone().filter(|_| kind.kind == Kind::Object && !kind.nullable && kind.classes.len() < 2) else {
            return unsupported(at, "handler that is a method of an object that the model does not know");
        };
        let is_workflow = class == self.workflow;
        let function = self.project.called_method(at, &frame.environment.scope, &class, name)?;
        let scope = function.scope.clone();
        let owner = self.object(owner, frame)?;
        if !is_dynamic && scope != self.workflow {
            return Ok(Method { function: unbound(&function, at), home: self.workflow_home(), owner: None });
        }

        Ok(Method { function, home: Home { class, scope, has_owner: !is_workflow }, owner: (!is_workflow).then_some(owner) })
    }

    pub(super) fn created_handler(&self, (environment, _, _, creator): &Creation, is_dynamic: bool, at: &At) -> (Rc<Function>, Home) {
        let function = &environment.function;
        if is_dynamic {
            let has_owner = creator.is_none() && environment.class != self.workflow;
            return (function.clone(), Home { class: environment.class.clone(), scope: environment.scope.clone(), has_owner });
        }
        if creator.is_none() && environment.scope != self.workflow {
            return (unbound(function, at), self.workflow_home());
        }

        (function.clone(), self.workflow_home())
    }

    pub(super) fn keeps_private_members(&self, function: &Function, delivery: &Registered, creator: Option<&Rc<Frame>>) -> Result<bool> {
        let Some(creator) = creator.filter(|creator| !delivery.is_dynamic && creator.environment.scope != self.workflow) else { return Ok(true) };

        Ok(!self.uses_private(function, &creator.environment.scope)?)
    }
}

pub(super) fn handler_environment(function: &Rc<Function>, home: &Home, creator: Option<&Rc<Frame>>, parameters: super::Parameters) -> Rc<Environment> {
    Environment::new(&home.class, home.scope.clone(), function.clone(), parameters, creator.map(|creator| creator.environment.clone()))
}

pub(super) fn is_unbound(function: &Function) -> bool {
    function.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Unknown(UNBOUND))))
}

fn unbound(method: &Function, at: &At) -> Rc<Function> {
    let expression = |node: Node| Expr { at: at.clone(), node };
    let positional = |node: Node| Argument { name: None, value: expression(node) };
    let text = || positional(Node::Unknown(UNBOUND));
    let previous = Node::New { class: "ErrorException".into(), arguments: vec![text()] };
    let error = expression(Node::New { class: "BadMethodCallException".into(), arguments: vec![text(), positional(Node::Int(0)), positional(previous)] });
    let body = vec![Statement { at: at.clone(), kind: StatementKind::Expression(expression(Node::Throw(Box::new(error)))) }];

    Rc::new(Function { result: None, doc_result: None, is_static: false, uses: vec![], body, ..method.clone() })
}
