use super::declared::{constant_type, declared_class, of_value};
use super::environment::Environment;
use super::expression::is_unknown_array;
use super::kind::Kind;
use super::shape::Type;
use super::syntax::mentions;
use super::variable::Target;
use super::{STANDARD_OBJECT, Types, UNTYPED};
use crate::api::{self};
use crate::ast::{At, Expr, Function, Hint};
use crate::compiler::CONSTRUCTOR;
use crate::documented_list::{documented_class, documented_list};
use crate::error::{Error, Result};
use crate::receiver::Member;
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

pub const REJECTED_VALUE: &str = "Temporal\\Internal\\Promise\\RejectedValue";

impl<'a> Types<'a> {
    pub fn property(&self, class: &str, name: &str) -> Result<Type> {
        let Some(property) = self.project.property(class, name)? else {
            if self.project.method(class, "__get")?.is_some() {
                let reason = format!("The property {class}::${name} has no declaration, and {class}::__get() gives its value");
                return Err(Error::Project(format!("{reason}.")));
            }
            return Err(Error::Project(format!("The property {class}::${name} does not exist.")));
        };
        if property.is_hooked {
            return Err(Error::at(&property.at, "Unsupported property hook"));
        }
        let declared = match property.hint.as_ref() {
            Some(Hint::Name(name)) if name == "self" => Type::of_class(Kind::Object, class),
            Some(Hint::Nullable(hint)) if matches!(hint.as_ref(), Hint::Name(name) if name == "self") => Type::of_class(Kind::Object, class).or_null(),
            hint => self.declared(hint)?,
        };
        let unknown = self.unknown.borrow().get(&property_key(&property.scope, name)).cloned();
        if declared.is(&[Kind::Object, Kind::Throwable, Kind::Logger, Kind::Enum]) {
            return Ok(unknown.unwrap_or(declared));
        }
        let key = format!("{class}::{name}");
        if let Some(resolved) = self.properties.borrow().get(&key) {
            return Ok(resolved.clone());
        }
        let (result, is_final) = self.guarded(key.clone(), || {
            let mut result = if declared.kind == Kind::Array { declared.clone() } else { Kind::Never.into() };
            if let Some(unknown) = unknown {
                result = result.join_written(unknown);
            }
            if let Some(default) = &property.default {
                let kind = constant_type(self.project.evaluate(default, &property.scope))?;
                result = result.join_written(if kind.is_opaque() { Type::unknown(&declared) } else { kind });
            }
            let methods = self.project.methods(class)?;
            for method in methods.iter().filter(|method| is_called(method, &methods)) {
                let environment = match method.name == CONSTRUCTOR && self.gets_no_arguments(class, method) {
                    true => {
                        let caller = Environment::new(class, class.into(), method.clone(), HashMap::new(), None);
                        self.call(class, method, &[], &caller)?
                    }
                    false => Environment::new(class, method.scope.clone(), method.clone(), HashMap::new(), None),
                };
                result = result.join_written(self.assigned(&method.body, &environment, Target::Property(name))?);
            }

            let documented = property.doc.as_ref().map(|doc| self.stub(doc, &HashMap::new())).transpose()?.flatten();
            Ok(match result.kind {
                _ if result.is_opaque() => documented.unwrap_or(result),
                _ if declared.is(&[Kind::Int, Kind::String, Kind::Bool]) => declared.clone(),
                _ if declared.kind == Kind::Scope && result.kind != Kind::Scope => declared.clone(),
                Kind::Array if result.element.is_none() => match &property.doc {
                    Some(doc) => result.join(self.documented_list(doc)?),
                    None => result,
                },
                Kind::Never => documented.unwrap_or_else(|| Kind::Mixed.into()),
                Kind::Array if result.element.is_none() => {
                    let list = property.doc.as_ref().map(|doc| documented_list(self, doc)).transpose()?.flatten();
                    list.map_or(result.clone(), |list| Type { nullable: result.nullable, ..list })
                }
                _ => result,
            })
        })?;
        if is_final {
            self.properties.borrow_mut().insert(key, result.clone());
        }

        Ok(result)
    }

    fn used_property(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<Type> {
        if let Some(property) = self.project.property(class, name)? {
            self.project.check_private_property(at, &environment.scope, &property)?;
        }

        self.property(class, name)
    }

    fn declared_static(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<(String, crate::ast::Property)> {
        let owner = match class {
            "self" => environment.scope.clone(),
            "static" => environment.class.clone(),
            "parent" => self.project.parent(&environment.scope)?,
            named => named.to_string(),
        };
        let lineage = self.project.scopes(&owner)?;
        let declared = lineage
            .iter()
            .find_map(|(scope, class)| Some((scope, class, class.properties.iter().find(|property| property.is_static && property.name == name)?)));
        match declared {
            Some((scope, declaring, property)) => {
                self.project.check_access(at, &environment.scope, (property.is_private, scope), &format!("static property {scope}::${name}"))?;
                Ok((declaring.name.clone(), property.clone()))
            }
            None => Err(Error::at(at, format!("Unsupported read of the undeclared static property {owner}::${name}"))),
        }
    }

    pub fn shared_property(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<Option<(Type, String)>> {
        let (declaring, property) = self.declared_static(at, class, name, environment)?;
        let reason = match self.project.static_write(&declaring, name)? {
            _ if !self.project.is_own(&declaring) => "its class is outside the project".to_string(),
            Some(write) => format!("{} changes it", crate::compiler::place(&write)),
            None => return Ok(None),
        };

        Ok(Some((declared_class(property.hint.as_ref().or(property.doc.as_ref()), &declaring), reason)))
    }

    pub fn static_hint(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<Option<Hint>> {
        let (declaring, property) = self.declared_static(at, class, name, environment)?;
        match self.project.is_own(&declaring) {
            true => Ok(property.hint),
            false => Err(Error::at(at, format!("Unsupported assignment to the static property {declaring}::${name} of a class outside the project"))),
        }
    }

    pub fn static_property(&self, at: &At, class: &str, name: &str, environment: &Environment) -> Result<Value> {
        let (declaring, property) = self.declared_static(at, class, name, environment)?;
        match (&property.default, &property.hint) {
            (Some(default), _) => self.project.evaluate(default, &declaring),
            (None, None) => Ok(Value::Null),
            (None, Some(_)) => Err(Error::at(at, format!("Unsupported read of the typed static property {declaring}::${name} without a default value"))),
        }
    }

    fn gets_no_arguments(&self, class: &str, constructor: &Function) -> bool {
        self.project.workflow(class).is_ok() && !crate::start::initializes(constructor)
    }

    pub(super) fn fetch(&self, at: &At, owner: &Expr, name: &str, environment: &Rc<Environment>) -> Result<Type> {
        let owner = self.receiver(owner, &Member::Property(name), environment)?;
        if let Some(kind) = api::info::field(&owner, name) {
            return Ok(kind);
        }
        match &owner.class {
            Some(class) if owner.kind == Kind::Opaque && class == STANDARD_OBJECT => Ok(Type::opaque(UNTYPED)),
            Some(class) if owner.kind == Kind::Opaque && self.is_data(&owner)? => {
                let property = self.project.properties(class)?.into_iter().find(|property| property.name == name);
                let kind = property.as_ref().map_or_else(|| Kind::Opaque.into(), |property| declared_class(property.hint.as_ref(), class));
                let doc = property.and_then(|property| property.doc).filter(|_| is_unknown_array(&kind));
                let element = doc.map(|doc| documented_class(self, &doc)).transpose()?.flatten();

                Ok(match element {
                    Some(element) => {
                        let element = Type { decoded: owner.decoded, ..Type::opaque(&element) };
                        Type { class: kind.class, nullable: kind.nullable, decoded: owner.decoded, ..Type::containing(Kind::Opaque, Some(element)) }
                    }
                    None => Type { decoded: owner.decoded, ..kind },
                })
            }
            _ if owner.is_opaque() => Ok(Type { decoded: owner.decoded, ..Kind::Opaque.into() }),
            Some(_) if owner.kind == Kind::Enum && name == "name" => Ok(Kind::String.into()),
            Some(class) if owner.kind == Kind::Enum && name == "value" => match self.project.cases(class)?.first().and_then(|case| case.get("value")) {
                Some(value) => Ok(of_value(value)),
                None => Err(Error::at(at, format!("The enum {class} has no value"))),
            },
            Some(class) if owner.kind == Kind::Object => self.used_property(at, class, name, environment),
            None if owner.kind == Kind::Object && !owner.classes.is_empty() => {
                owner.classes.iter().try_fold(Kind::Never.into(), |result: Type, class| Ok(result.join(self.used_property(at, class, name, environment)?)))
            }
            _ if owner.kind == Kind::Promise => Ok(Kind::Opaque.into()),
            Some(class) if owner.kind == Kind::Throwable && class == REJECTED_VALUE && name == "value" => Ok(Kind::Mixed.into()),
            _ if owner.kind == Kind::Never => {
                self.cycles.mark();
                Ok(owner)
            }
            _ => Err(Error::at(at, format!("Unsupported property of the type {}", owner.kind))),
        }
    }
}

pub(super) fn property_key(scope: &str, name: &str) -> String {
    format!("property {scope}::{name}")
}

fn is_called(method: &Function, methods: &[Rc<Function>]) -> bool {
    if !method.is_private || !method.attributes.is_empty() || method.name.starts_with("__") {
        return true;
    }

    methods.iter().any(|caller| mentions(&caller.body, &method.name))
}
