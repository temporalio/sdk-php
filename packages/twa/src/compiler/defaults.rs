use super::operators::outside_the_range;
use super::{Compiler, NULL, OPAQUE, place};
use crate::ast::{Expr, Function, Node, Parameter};
use crate::error::{Action, Error, Result};
use crate::tla;
use crate::types::Kind;
use serde_json::Value;

const UNINITIALIZED: &str = "Uninitialized";

impl<'a> Compiler<'a> {
    pub(super) fn constant(&self, expression: &Expr, scope: &str) -> Result<String> {
        let value = self.project.evaluate(expression, scope)?;
        if tla::outside_the_model(&value).is_some() {
            return Err(outside_the_range(&expression.at));
        }

        Ok(tla::literal(&value))
    }

    pub fn fields(&mut self, class: &str) -> Result<Vec<(String, String)>> {
        let mut fields = vec![];
        for property in self.project.properties(class)? {
            if property.is_hooked || !self.types.property(class, &property.name)?.is_static() {
                let value = match (&property.default, &property.hint) {
                    (Some(default), _) => self.default_value(&property, default)?,
                    (None, Some(_)) if !property.is_hooked => UNINITIALIZED.into(),
                    _ => NULL.into(),
                };
                fields.push((property.name, value));
            }
        }

        Ok(fields)
    }

    pub(super) fn default_value(&mut self, property: &crate::ast::Property, default: &Expr) -> Result<String> {
        if self.types.is_unknown_constant(default, &property.scope) {
            self.assume_unknown(&format!("the default value of the property {}::${}", property.scope, property.name), &default.at);
            return Ok(OPAQUE.into());
        }

        self.constant(default, &property.scope)
    }

    pub(super) fn entry_values(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<Vec<String>> {
        if self.gets_input(method) {
            return Ok(method.parameters.iter().map(|_| OPAQUE.into()).collect());
        }
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            result.push(match (arguments.get(position), self.default_of(parameter)) {
                _ if parameter.variadic => tla::literal(&arguments[position.min(arguments.len())..].to_vec().into()),
                (Some(Value::Null), _) if declared.nullable => NULL.into(),
                (Some(value), _) if declared.kind == Kind::Enum => {
                    let class = declared.class.as_deref().unwrap_or_default();
                    let name = value.get("name").filter(|name| name.is_string());
                    match self.project.cases(class)?.into_iter().find(|case| name.is_some_and(|name| case.get("name") == Some(name))) {
                        Some(case) => tla::literal(&case),
                        None => {
                            let reason = format!(
                                "The JSON converter of the SDK accepts only {{\"name\": <case>}} with a case of {class} for the argument ${}. The workflow fails with the JSON value {value}",
                                parameter.name
                            );
                            let shape = format!("\"arguments\" with {{\"name\": \"<case>\"}} for ${}", parameter.name);
                            return Err(Error::refused(&parameter.at, reason, &Action::Give(&shape)));
                        }
                    }
                }
                (Some(value), _) => {
                    if declared.kind != Kind::Object && tla::without_floats(value) != *value {
                        self.assume_unknown(&format!("the float in the argument ${}", parameter.name), &parameter.at);
                    }
                    tla::literal(value)
                }
                (None, Some(Expr { node: Node::New { .. }, .. })) if declared.kind == Kind::Object => NULL.into(),
                (None, Some(default)) => self.constant(default, scope)?,
                (None, None) => {
                    self.assume(format!(
                        "The tool has no value for the argument ${} of {scope}::{}() in {}. It takes the argument as a value that the model does not know.",
                        parameter.name,
                        method.name,
                        place(&parameter.at)
                    ));
                    OPAQUE.into()
                }
            });
        }

        Ok(result)
    }

    pub(super) fn defaults(&self, function: &Function, class: &str) -> Result<Vec<String>> {
        let defaults = function.parameters.iter().map(|parameter| match &parameter.default {
            Some(default) => self.constant(default, class),
            None => Ok(NULL.into()),
        });

        defaults.collect()
    }

    pub(super) fn default_of<'b>(&self, parameter: &'b Parameter) -> Option<&'b Expr> {
        parameter.default.as_ref().filter(|_| self.types.takes_defaults())
    }
}
