use super::origins::{Origin, Origins, Search, literal};
use super::variables::Target;
use crate::ast::{Argument, Expr, Node};
use crate::compiler::CONSTRUCTOR;
use crate::types::{Environment, argument};
use serde_json::Value;
use std::rc::Rc;

impl Search<'_, '_> {
    pub(super) fn property(&self, owner: &Expr, name: &str, environment: &Rc<Environment>) -> Origins {
        if matches!(&owner.node, Node::Variable(this) if this == "this") {
            return self.property_of(&environment.class, name);
        }
        let owners = self.of(owner, environment);
        if owners.is_open || owners.is_empty() {
            return self.class_of(owner, environment).map_or_else(Origins::open, |class| self.property_of(&class, name));
        }

        owners.each(|Origin { value, environment }| match &value.node {
            Node::ClassConstant { class, name: case } => self.case_field(value, class, Some(case), name, environment),
            Node::New { class, arguments } => match self.types.static_class(class, environment) {
                Ok(class) => self.created(&class, name, arguments, environment),
                Err(_) => Origins::open(),
            },
            Node::Null => Origins::default(),
            _ => self.class_of(value, environment).map_or_else(Origins::open, |class| self.property_of(&class, name)),
        })
    }

    fn property_of(&self, class: &str, name: &str) -> Origins {
        let project = self.types.project;
        if project.cases(class).is_ok_and(|cases| !cases.is_empty()) {
            return self.case_of_class(class, name);
        }
        let Ok(Some(property)) = project.property(class, name) else { return Origins::open() };
        if !project.is_own(class) {
            return Origins::open();
        }
        self.once(format!("property {}::{name}", property.scope), || {
            let mut result = self.written_anywhere(class, name);
            if let Ok(Some(constructor)) = project.method(class, CONSTRUCTOR) {
                let environment = self.method_environment(class, constructor.clone());
                if let Some(default) = &property.default {
                    result = result.join(self.of(default, &self.in_class(&property.scope, &environment)));
                }
                if let Some(position) = constructor.parameters.iter().position(|parameter| parameter.promoted && parameter.name == name) {
                    result = result.join(self.parameter(position, &environment));
                }
            } else if let Some(default) = &property.default {
                result = result.join(self.without_a_constructor(class, &property.scope, default));
            }
            result.or_open()
        })
    }

    fn without_a_constructor(&self, class: &str, scope: &str, default: &Expr) -> Origins {
        match self.types.project.methods(class).ok().and_then(|methods| methods.into_iter().next()) {
            Some(method) => self.of(default, &self.in_class(scope, &self.method_environment(class, method))),
            None => Origins::open(),
        }
    }

    fn written_anywhere(&self, class: &str, name: &str) -> Origins {
        let target = Target::Property { class, name };

        self.reachable_methods().iter().map(|method| self.written(&method.function.body, method, target)).fold(Origins::default(), Origins::join)
    }

    fn created(&self, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Origins {
        let constructor = self.types.project.method(class, CONSTRUCTOR).ok().flatten();
        let promoted = constructor.as_ref().and_then(|constructor| {
            let position = constructor.parameters.iter().position(|parameter| parameter.promoted && parameter.name == name)?;
            Some((position, &constructor.parameters[position]))
        });
        let Some((position, parameter)) = promoted else { return self.property_of(class, name) };
        let given = match argument(arguments, position, name) {
            _ if arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) => Origins::open(),
            Some(given) => self.of(given, environment),
            None => parameter.default.as_ref().map_or_else(Origins::open, |default| self.of(default, &self.in_class(class, environment))),
        };

        given.join(self.written_anywhere(class, name))
    }

    fn case_of_class(&self, class: &str, name: &str) -> Origins {
        let Some(method) = self.reachable_methods().first().cloned() else { return Origins::open() };
        let at = method.function.at.clone();

        self.case_field(&Expr { at, node: Node::Null }, class, None, name, &method)
    }

    fn case_field(&self, value: &Expr, class: &str, case: Option<&str>, field: &str, environment: &Rc<Environment>) -> Origins {
        let cases = self.types.project.cases(class).unwrap_or_default();
        let fields = cases.iter().filter(|known| case.is_none_or(|case| known["name"] == case)).map(|known| &known[field]);
        let texts = fields.map(|field| match field {
            Value::Null => Origins::open(),
            field => Origins::one(literal(&value.at, field), environment),
        });

        texts.fold(Origins::default(), Origins::join).or_open()
    }
}
