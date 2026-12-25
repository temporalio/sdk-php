use super::counted::label;
use super::rule::{Call, Expression};
use crate::error::{Error, Result};
use crate::tla;
use crate::types::{Objects, Types};
use indexmap::IndexMap;
use std::cell::{Cell, RefCell};

pub struct Names<'a> {
    pub class: &'a str,
    pub types: Option<&'a Types<'a>>,
    pub classes: Option<&'a Types<'a>>,
    pub operations: Option<Vec<&'a str>>,
    pub fields: Vec<&'a str>,
    pub messages: Vec<&'a str>,
    pub updates: Vec<&'a str>,
    pub queries: Vec<&'a str>,
    pub received: RefCell<Vec<(String, String)>>,
    pub queried: RefCell<Vec<Call>>,
    pub logged: Cell<bool>,
    pub named: RefCell<Vec<(String, String)>>,
    pub undelivered: String,
    pub origins: Option<&'a IndexMap<String, Vec<String>>>,
}

impl Names<'_> {
    pub(super) fn located(&self, expression: &Expression, rule: &str) -> Result<Option<String>> {
        let hidden = || Error::Project(format!("The rule {rule} compares an object that the model cannot show."));
        let (mut set, path) = match expression {
            Expression::Result(path) => {
                if self.types.is_some_and(|types| types.hidden_object.get()) {
                    return Err(hidden());
                }
                ("CompletedResult".to_string(), path.as_slice())
            }
            Expression::Continuation(path) => {
                if self.types.is_some_and(|types| types.hidden_object.get()) {
                    return Err(hidden());
                }
                let Some((index, rest)) = path.split_first().filter(|(index, _)| index.parse::<usize>().is_ok_and(|number| number.to_string() == **index))
                else {
                    return Err(Error::Project("The path of a continuation starts with the index of an argument.".into()));
                };
                (format!("ContinuedArgument({index})"), rest)
            }
            Expression::Property(path) => {
                let Some((field, rest)) = path.split_first() else {
                    return Err(Error::Project("The path of a property is empty.".into()));
                };
                if !self.fields.contains(&field.as_str()) {
                    let mut fields = self.fields.clone();
                    if let Some(types) = self.classes {
                        fields.retain(|name| !types.property(self.class, name).is_ok_and(|kind| kind.is_static()));
                    }
                    return Err(Error::missing(&format!("the rule {rule}"), "property", field, fields));
                }
                self.declared(rest, field, rule)?;
                let mut value = format!("Initialized(Workflow.{})", tla::identifier(field));
                if let Some(types) = self.types {
                    let kind = types.property(self.class, field)?;
                    value = crate::compiler::Compiler::show(types, &kind.objects, &value, "state", &[], false, false).ok_or_else(hidden)?;
                }
                (format!("{{{value}}}"), rest)
            }
            Expression::Query(call) if self.queries.contains(&call.name.as_str()) => {
                self.queried.borrow_mut().push(call.clone());
                return Ok(Some(format!("state.queries[{}]", tla::string(&label(call)))));
            }
            Expression::Query(call) => return Err(Error::Project(format!("The workflow has no query {}.", call.name))),
            _ => return Ok(None),
        };
        for key in path {
            set = format!("UNION {{IF item = Opaque THEN {{Opaque}} ELSE Entries(item, {}) : item \\in {set}}}", tla::key(key));
        }
        Ok(Some(set))
    }

    fn declared(&self, path: &[String], field: &str, rule: &str) -> Result<()> {
        let Some(types) = self.classes else {
            return Ok(());
        };
        let mut objects = types.property(self.class, field).map(|kind| kind.objects).unwrap_or_default();
        for key in path {
            let Objects::One(class) = objects else {
                return Ok(());
            };
            objects = match types.property(&class, key) {
                Ok(kind) => kind.objects,
                Err(Error::Project(message)) if message == format!("The property {class}::${key} does not exist.") => {
                    let properties = types.project.properties(&class)?;
                    return Err(Error::missing(
                        &format!("the rule {rule}"),
                        "property",
                        key,
                        properties.iter().map(|property| property.name.as_str()).collect(),
                    ));
                }
                Err(_) => Objects::Unknown,
            };
        }

        Ok(())
    }

    pub(super) fn known(&self, name: &str, rule: &str) -> Result<String> {
        self.named.borrow_mut().push((rule.into(), name.into()));
        if self.operations.as_ref().is_some_and(|operations| !operations.contains(&name)) {
            return Err(Error::missing(&format!("the rule {rule}"), "activity or child workflow", name, self.operations.clone().unwrap_or_default()));
        }

        Ok(tla::string(name))
    }
}
