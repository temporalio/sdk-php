use super::environment::Environment;
use super::kind::Kind;
use super::shape::{OperationId, Type};
use super::syntax::constant;
use super::{DEFERRED, HEADER, TIME_CLASSES, Types, UNTYPED, WORKFLOW};
use crate::api::getters::Getter;
use crate::api::objects::{self, Receiver};
use crate::api::{self};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::{Error, INSTALL_SDK, Result};
use crate::operation_names::{self, Names, SOME_OPERATION};
use crate::php::{is_php_class, is_php_data};
use crate::project::is_built_in;
use crate::receiver::Member;
use std::rc::Rc;

pub const INPUT_METHODS: [&str; 4] = ["count", "isEmpty", "getValue", "getValues"];

impl<'a> Types<'a> {
    pub(super) fn method(&self, at: &At, builder: &Expr, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let owner = self.receiver(builder, &Member::Method(name), environment)?;
        let unsupported = || Err(Error::at(at, format!("Unsupported method {name}() of the type {}", owner.kind)));
        if api::info::is_attribute_getter(&owner, name) {
            return Ok(Type::opaque(UNTYPED).or_null());
        }
        if api::stubs::child_id(&owner, name).is_some() || api::stubs::known_external(self, builder, name, environment)?.is_some() {
            return Ok(Kind::String.into());
        }
        if let Some(result) = objects::result(&owner) {
            return result(self, &api::Call { at, name, arguments }, &Receiver { owner: builder, holder: &owner }, environment);
        }

        Ok(match (owner.kind, &owner.class) {
            _ if self.is_context(&owner) => match name {
                "getHeader" => Type::opaque(HEADER),
                "getCurrentContext" => return Err(Error::at(at, format!("Unsupported call of {name}() on the workflow context"))),
                _ => self.context_method(at, builder, name, arguments, environment)?,
            },
            (Kind::Null, _) => Kind::Never.into(),
            _ if owner.is_input() && INPUT_METHODS.contains(&name) => self.input_part(&owner, name, arguments, environment)?,
            (Kind::Opaque, Some(class)) if self.is_data(&owner)? => {
                self.built(builder, self.declared_result_class(class, name, arguments, environment)?, environment)?
            }
            _ if owner.is_opaque() => Kind::Opaque.into(),
            (Kind::Never, _) if name == "getPrevious" => Type::from(Kind::Throwable).or_null(),
            (Kind::Never, _) => {
                self.cycles.mark();
                owner
            }
            _ if self.has_unknown_result(&owner, name)? => Kind::Opaque.into(),
            (Kind::Object, Some(class)) if self.is_setter(class, name)? => owner,
            (Kind::Enum, Some(class)) if !owner.nullable && self.project.method(class, name)?.is_some() => {
                self.user_method(at, class, name, arguments, environment)?
            }
            (Kind::Object, Some(class)) => self.built(builder, self.user_method(at, class, name, arguments, environment)?, environment)?,
            _ => return unsupported(),
        })
    }

    pub(super) fn created(&self, at: &At, class: &str, environment: &Rc<Environment>) -> Result<Type> {
        match class {
            "self" => Ok(Type::of_class(Kind::Object, &environment.scope)),
            "static" => Ok(Type::of_class(Kind::Object, &environment.class)),
            DEFERRED => Ok(Kind::Deferred.into()),
            _ if TIME_CLASSES.contains(&class) => Ok(Type::opaque(class)),
            _ if is_built_in(class) || self.project.exists(class)? => self.named(class),
            _ if self.project.lacks_the_sdk_for(class)? => {
                Err(Error::refused(at, format!("The project has no Temporal PHP SDK, so the class {class} does not exist"), &INSTALL_SDK))
            }
            _ if is_php_data(class) => Ok(Type::opaque(class)),
            _ if is_php_class(class) => Err(Error::at(at, format!("Unsupported object of the PHP class {class}"))),
            _ => Ok(Type::opaque(UNTYPED)),
        }
    }

    fn context_method(&self, at: &At, context: &Expr, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let result = self.workflow_method(at, name, arguments, environment)?;
        let is_current = matches!(&constant(context, &environment.function).node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name == "getCurrentContext");
        if !is_current && !self.is_value(&result)? {
            return Err(Error::at(at, format!("Unsupported call of {name}() on a workflow context of another function")));
        }

        Ok(result)
    }

    pub(super) fn operation(&self, kind: Kind, operands: &[&Expr], environment: &Rc<Environment>) -> Result<Type> {
        for operand in operands {
            let operand = self.of(operand, environment)?;
            if operand.is_opaque() || kind == Kind::String && self.has_unknown_text(&operand)? {
                return Ok(Type::opaque(kind.to_string()));
            }
        }

        Ok(kind.into())
    }

    pub fn activity_result(&self, at: &At, class: &str, name: &str) -> Result<Type> {
        if self.project.has_no_activity(at, class, name)? {
            return Ok(Type::promise(Kind::Null));
        }
        let (name, method, _) = self.project.activity(at, class, name)?;
        if let Some(doc) = &method.doc_result {
            self.documented_results.borrow_mut().insert(name.clone(), doc.clone());
        }

        Ok(operation(&name, self.refined(&name, method.result.as_ref())?))
    }

    pub(crate) fn child_result(&self, workflow: &str, stub: &Expr, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        if workflow == SOME_OPERATION {
            return self.result_of_each(&operation_names::of_child(self, stub, environment), arguments, position, environment);
        }

        self.named_result(workflow, arguments, position, environment)
    }

    pub(super) fn result_of_each(&self, names: &Names, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        names.all().try_fold(Kind::Never.into(), |result: Type, name| Ok(result.join(self.named_result(name, arguments, position, environment)?)))
    }

    pub(crate) fn child_type(&self, name: &Expr, environment: &Rc<Environment>) -> Result<String> {
        let names = operation_names::of(self, name, environment)?;

        Ok(names.constant().unwrap_or(SOME_OPERATION).into())
    }

    pub(super) fn built(&self, builder: &Expr, result: Type, environment: &Rc<Environment>) -> Result<Type> {
        if result.is(&[Kind::Activity, Kind::Child]) && result.options.id == OperationId::Foreign {
            return Ok(Type { options: self.builder_options(builder, result.options.clone(), environment)?, ..result });
        }

        Ok(result)
    }

    pub fn failure_getter(&self, getter: &Getter, class: Option<&str>) -> Type {
        getter.result(class, &self.options.failures)
    }
}

pub(crate) fn operation(name: &str, result: Type) -> Type {
    Type { class: Some(name.into()), ..Type::promise(result) }
}
