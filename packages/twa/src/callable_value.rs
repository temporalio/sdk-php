use crate::ast::{Argument, ClassKind, Expr, Function, Hint, Node, Operator, Parameter};
use crate::callable_place::{Caller, ClassPlaces, Places, only_caller};
use crate::error::Result;
use crate::php::facts;
use crate::prelude::{applied, from_callable, reference};
use crate::tla;
use crate::types::{Environment, Types, WORKFLOW, bind, is_relative};
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

pub const UNKNOWN_CALLABLE: &str = "callable that the model does not know";

pub fn as_closure(value: Expr) -> Expr {
    let at = value.at;
    let node = match value.node {
        Node::Binary(Operator::Coalesce, given, otherwise) => Node::Binary(Operator::Coalesce, Box::new(as_closure(*given)), Box::new(as_closure(*otherwise))),
        node => {
            let value = Expr { at: at.clone(), node };
            closure(&value).unwrap_or(value.node)
        }
    };

    Expr { at, node }
}

fn closure(value: &Expr) -> Option<Node> {
    match &value.node {
        Node::Array(_) => from_callable(value).or_else(|| applied(value, vec![]).map(|_| reference(&value.at, value.clone()))),
        Node::String(name) => match name.split_once("::") {
            Some((class, _)) => !is_relative(class),
            None => facts(name).is_known(),
        }
        .then(|| reference(&value.at, value.clone())),
        _ => None,
    }
}

pub fn facade_method(function: &Function) -> Option<String> {
    match applied(function.reference.as_deref()?, vec![])? {
        Node::StaticMethod { class, name, .. } if class == WORKFLOW => Some(name),
        _ => None,
    }
}

pub fn facade_entry(method: &str) -> String {
    tla::string(&format!("{WORKFLOW}::{method}"))
}

fn accepts_callable(hint: &Hint) -> bool {
    match hint {
        Hint::Name(name) => name == "callable",
        Hint::Nullable(inner) => accepts_callable(inner),
        Hint::Union(members) => members.iter().any(accepts_callable),
        _ => false,
    }
}

pub fn is_optional_callable(parameter: &Parameter) -> bool {
    let is_null = matches!(parameter.default.as_ref().map(|default| &default.node), Some(Node::Null));

    is_null
        && matches!(&parameter.hint, Some(Hint::Nullable(hint)) if matches!(hint.as_ref(), Hint::Name(name) if ["callable", "Closure"].contains(&name.as_str())))
}

impl Types<'_> {
    pub fn referenced_method(&self, function: &Function, environment: &Rc<Environment>) -> Result<Option<Rc<Environment>>> {
        let Some(Node::StaticMethod { class, name, .. }) = function.reference.as_deref().and_then(|target| applied(target, vec![])) else {
            return Ok(None);
        };
        if !self.is_own_class(&class) {
            return Ok(None);
        }
        let source = self.static_class(&class, environment)?;
        let Some(method) = self.project.method(&source, &name)?.filter(|method| method.is_static) else { return Ok(None) };
        let late = self.late_class(&class, &method, environment)?;

        Ok(Some(Environment::new(&late, method.scope.clone(), method, HashMap::new(), None)))
    }

    pub fn call_of_reference(&self, callee: &Function, arguments: &[Argument], call: &Expr) -> Option<Expr> {
        let target = callee.reference.as_deref().filter(|_| callee.name.is_empty())?;
        let node = applied(target, arguments.to_vec())?;
        let is_own = matches!(&node, Node::StaticMethod { class, .. } if self.is_own_class(class));

        (!is_own).then(|| Expr { at: call.at.clone(), node })
    }

    pub fn with_closures<'b>(&self, scope: &str, method: &Function, arguments: &'b [Argument], caller: &Rc<Environment>) -> Result<Cow<'b, [Argument]>> {
        let mut result = Cow::Borrowed(arguments);
        for (parameter, index) in method.parameters.iter().zip(bind(&method.parameters, arguments).unwrap_or_default()) {
            if let Some(index) = index
                && parameter.hint.as_ref().is_some_and(accepts_callable)
                && matches!(&arguments[index].value.node, Node::Array(_) | Node::String(_) | Node::Binary(Operator::Coalesce, ..))
                && let Some(user) = self.only_caller(scope, method, &parameter.name)?
                && self.is_visible(&arguments[index].value, caller, user == Caller::OwnClass && caller.scope == scope)?
            {
                result.to_mut()[index].value = self.closure_of(&arguments[index].value);
            }
        }

        Ok(result)
    }

    fn only_caller(&self, scope: &str, method: &Function, parameter: &str) -> Result<Option<Caller>> {
        let Some(class) = self.project.find(scope)? else { return Ok(None) };
        let parents = class.parents.iter().map(|parent| self.project.find(parent)).collect::<Result<Vec<_>>>()?;
        let uses_traits = parents.iter().flatten().any(|parent| parent.kind == ClassKind::Trait);

        Ok(only_caller(parameter, &Places::of(&method.body), &ClassPlaces::of(&class, uses_traits)))
    }

    fn is_visible(&self, value: &Expr, caller: &Rc<Environment>, is_same_class: bool) -> Result<bool> {
        if let Node::Binary(Operator::Coalesce, given, otherwise) = &value.node {
            return Ok(self.is_visible(given, caller, is_same_class)? && self.is_visible(otherwise, caller, is_same_class)?);
        }
        let (class, name) = match applied(value, vec![]) {
            Some(Node::StaticMethod { class, name, .. }) if self.is_own_class(&class) => (Some(self.static_class(&class, caller)?), name),
            Some(Node::Method { owner, name, .. }) => (self.of(&owner, caller)?.class, name),
            _ => return Ok(true),
        };
        let method = class.map(|class| self.project.method(&class, &name)).transpose()?.flatten();

        Ok(is_same_class || method.is_none_or(|method| method.is_public))
    }

    fn closure_of(&self, value: &Expr) -> Expr {
        let place = (Rc::as_ptr(&value.at.file).cast(), value.at.span.start);

        self.closures.borrow_mut().entry(place).or_insert_with(|| as_closure(value.clone())).clone()
    }

    fn is_own_class(&self, class: &str) -> bool {
        is_relative(class) || self.project.is_own(class)
    }
}
