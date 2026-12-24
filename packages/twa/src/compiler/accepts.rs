use super::{CONSTRUCTOR, Compiler, unsupported};
use crate::ast::{At, Expr, Hint, Shape};
use crate::error::{Error, Result};
use crate::prelude::PRELUDE_FILE;
use crate::routine::Frame;
use crate::types::{ACTIVITY_PROXY, CHILD_PROXY, Kind, NEXUS_HANDLE, NEXUS_PROXY, NUMBER, Type};
use std::rc::Rc;

const GENERATOR_CLASSES: [&str; 3] = ["Generator", "Iterator", "Traversable"];
const PROMISE_INTERFACE: &str = "React\\Promise\\PromiseInterface";
const UNTYPED_ACTIVITY: &str = "Temporal\\Workflow\\ActivityStubInterface";
const UNTYPED_CHILD: &str = "Temporal\\Workflow\\ChildWorkflowStubInterface";
const EXTERNAL_PROXY: &str = "Temporal\\Internal\\Workflow\\ExternalWorkflowProxy";
const UNTYPED_EXTERNAL: &str = "Temporal\\Workflow\\ExternalWorkflowStubInterface";
const UNTYPED_NEXUS: &str = "Temporal\\Workflow\\NexusServiceStubInterface";

impl<'a> Compiler<'a> {
    pub(super) fn check_assigned(&mut self, owner: &Expr, name: &str, value: String, passed: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let holder = self.types.of(owner, &frame.environment)?;
        let Some(class) = holder.class.filter(|_| holder.kind != Kind::Opaque) else {
            return Ok(value);
        };
        let Some(property) = self.project.properties(&class)?.into_iter().find(|property| property.name == name) else {
            return Ok(value);
        };
        let Some(hint) = &property.hint else {
            return Ok(value);
        };
        if self.fits(hint, passed, &property.scope)? {
            return Ok(value);
        }
        let fits = self.accepts(hint, passed, &property.scope)?;
        let Some(declared) = hint_name(hint) else {
            return unsupported(at, format_args!("assignment of a value that can fail the union or relative type of {}::${name}", property.scope));
        };
        let problem = |given: &str| format!("Cannot assign {given} to property {}::${name} of type {declared}", property.scope);
        match fits {
            Some(true) => {
                let place = self.slot(frame, "value");
                self.store(&place, &value, at)?;
                let (failed, stored) = (self.next(frame, at), self.next(frame, at));
                self.branch(&format!("{} = Null", self.load(&place)), &failed, &stored, &failed, at)?;
                self.type_error(&problem("null"), frame, at)?;
                self.jump(&stored, &stored, at)?;
                Ok(self.load(&place))
            }
            Some(false) if passed.kind == Kind::Null || self.is_strict(at)? => {
                let Some(given) = given_name(passed) else {
                    return unsupported(
                        at,
                        format_args!("assignment of the type {} to the property {}::${name} of type {declared}", self.type_name(passed), property.scope),
                    );
                };
                self.type_error(&problem(given), frame, at)?;
                Ok(value)
            }
            Some(false) => {
                unsupported(at, format_args!("assignment of the type {} that PHP converts to the type of {}::${name}", self.type_name(passed), property.scope))
            }
            None if self.assumes_fit(passed, hint, &format!("the property {}::${name}", property.scope), at)? => Ok(value),
            None => unsupported(at, format_args!("assignment of a value of an unknown type to the typed property {}::${name}", property.scope)),
        }
    }

    pub(super) fn is_strict(&self, at: &At) -> Result<bool> {
        if &*at.file == PRELUDE_FILE {
            return Ok(true);
        }
        let path = self.project.directory.join(&*at.file);
        let text = std::fs::read_to_string(&path).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;

        Ok(text.split_whitespace().collect::<String>().contains("declare(strict_types=1)"))
    }

    pub(super) fn type_name(&self, kind: &Type) -> String {
        match (&kind.class, kind.kind) {
            (Some(class), Kind::Object | Kind::Enum | Kind::Throwable) => class.clone(),
            _ => kind.kind.to_string(),
        }
    }

    pub(super) fn fits(&self, hint: &Hint, passed: &Type, scope: &str) -> Result<bool> {
        Ok(self.accepts(hint, passed, scope)? == Some(true) && (!passed.nullable || self.accepts(hint, &Kind::Null.into(), scope)? == Some(true)))
    }

    pub(super) fn accepts(&self, hint: &Hint, passed: &Type, scope: &str) -> Result<Option<bool>> {
        if passed.kind == Kind::Never {
            return Ok(Some(true));
        }
        match hint {
            Hint::Nullable(_) if passed.kind == Kind::Null => Ok(Some(true)),
            Hint::Nullable(inner) => self.accepts(inner, passed, scope),
            Hint::Union(members) => {
                let mut result = Some(false);
                for member in members {
                    result = match (result, self.accepts(member, passed, scope)?) {
                        (Some(true), _) | (_, Some(true)) => Some(true),
                        (None, _) | (_, None) => None,
                        _ => Some(false),
                    };
                }
                Ok(result)
            }
            Hint::Name(name) if matches!(name.to_ascii_lowercase().as_str(), "self" | "static") => self.accepts_class(scope, passed),
            Hint::Name(name) => self.accepts_class(name, passed),
            Hint::Object
                if passed.is(&[Kind::Object, Kind::Enum, Kind::Throwable, Kind::Closure, Kind::Promise, Kind::Scope]) || handle_class(passed).is_some() =>
            {
                Ok(Some(true))
            }
            Hint::Object | Hint::Generic(..) | Hint::Shape(_) | Hint::Other => Ok(None),
        }
    }

    fn accepts_class(&self, name: &str, passed: &Type) -> Result<Option<bool>> {
        let declared = self.types.named(name)?;
        let is_value = |kind: &Type| kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Array, Kind::Null]);
        let is_known = name == "mixed" || declared.kind != Kind::Mixed;
        Ok(match () {
            _ if name == "mixed" => Some(true),
            _ if passed.kind == Kind::Null => Some(declared.kind == Kind::Null),
            _ if passed.kind == Kind::Opaque => {
                passed.class.as_deref().filter(|class| *class == name || self.project.is_a(class, name).unwrap_or(false)).map(|_| true)
            }
            _ if passed.is(&[Kind::Mixed, Kind::Ambiguous]) => None,
            _ if passed.kind == Kind::Generator && matches!(name, "Generator" | "Iterator" | "Traversable" | "iterable") => Some(true),
            _ if name == "float" && passed.kind == Kind::Int => Some(true),
            _ if passed.kind == declared.kind && is_known => match (&declared.class, &passed.class) {
                (None, _) => Some(true),
                (Some(expected), None) if passed.kind == Kind::Throwable && expected.eq_ignore_ascii_case("Throwable") => Some(true),
                (Some(expected), Some(actual)) if self.project.is_a(actual, expected)? => Some(true),
                _ => None,
            },
            _ if matches!(&passed.class, Some(actual) if self.project.is_a(actual, name).unwrap_or(false)) => Some(true),
            _ if is_value(passed) || is_known && is_value(&declared) || name == "float" => Some(false),
            _ if handle_class(passed) == Some(name) || passed.is(&[Kind::Promise, Kind::Scope]) && name == PROMISE_INTERFACE => Some(true),
            _ if passed.kind == Kind::Generator && GENERATOR_CLASSES.iter().any(|class| class.eq_ignore_ascii_case(name)) => Some(true),
            _ => None,
        })
    }

    pub(super) fn check_write(&self, owner: &Expr, name: &str, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let Some(class) = self.types.of(owner, &frame.environment)?.class else {
            return Ok(());
        };
        let environment = &frame.environment;
        let in_constructor = environment.function.name == CONSTRUCTOR && environment.function.shape == Shape::Method;
        let property = self.project.property(&class, name)?;
        if let Some(property) = &property {
            self.project.check_private_property(at, &environment.scope, property)?;
        }
        match property {
            Some(property) if property.is_readonly && !(in_constructor && environment.scope == property.scope) => {
                unsupported(at, "assignment to a readonly property outside the constructor of its class")
            }
            _ => Ok(()),
        }
    }
}

fn handle_class(kind: &Type) -> Option<&'static str> {
    match (kind.kind, &kind.class) {
        (Kind::Activity, Some(_)) => Some(ACTIVITY_PROXY),
        (Kind::Activity, None) => Some(UNTYPED_ACTIVITY),
        (Kind::Child, Some(_)) => Some(CHILD_PROXY),
        (Kind::Child, None) => Some(UNTYPED_CHILD),
        (Kind::External, Some(_)) => Some(EXTERNAL_PROXY),
        (Kind::External, None) => Some(UNTYPED_EXTERNAL),
        (Kind::Nexus, Some(_)) => Some(NEXUS_PROXY),
        (Kind::Nexus, None) => Some(UNTYPED_NEXUS),
        (Kind::NexusHandle, _) => Some(NEXUS_HANDLE),
        _ => None,
    }
}

pub(super) fn given_name(kind: &Type) -> Option<&'static str> {
    match kind.kind {
        Kind::Null => Some("null"),
        Kind::Int => Some("int"),
        Kind::String => Some("string"),
        Kind::Array => Some("array"),
        _ => None,
    }
}

pub(super) fn contradicts(passed: &Type, hint: &Hint) -> bool {
    let Some(class) = passed.class.as_deref().filter(|class| *class != "mixed") else {
        return false;
    };
    let name = match hint {
        Hint::Nullable(hint) => return contradicts(passed, hint),
        Hint::Name(name) => name.as_str(),
        _ => return false,
    };

    match (is_class_name(class), is_class_name(name)) {
        (true, true) => false,
        (true, false) => name != "object",
        (false, true) => true,
        (false, false) => class != name && !matches!((class, name), ("int" | NUMBER, "float") | (NUMBER, "int")),
    }
}

pub(super) fn is_class_name(name: &str) -> bool {
    !["mixed", NUMBER, "object", "array", "iterable", "int", "string", "bool", "float", "null", "true", "false"].contains(&name)
}

pub(super) fn hint_name(hint: &Hint) -> Option<String> {
    match hint {
        Hint::Name(name) if !matches!(name.to_ascii_lowercase().as_str(), "self" | "static" | "parent") => Some(name.clone()),
        Hint::Nullable(hint) => hint_name(hint).map(|name| format!("?{name}")),
        _ => None,
    }
}
