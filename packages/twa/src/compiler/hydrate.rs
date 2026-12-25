use super::routine::Initialization;
use super::{Compiler, NULL, OPAQUE, unsupported};
use crate::ast::{At, ClassKind, Expr, Hint, Node};
use crate::error::{Action, Error, Result};
use crate::routine::{Frame, Place};
use crate::tla;
use crate::types::{Kind, Type, check_type, of_value};
use crate::unknown_data::holds_unknown;
use crate::unknown_data::is_unknown;
use crate::unknown_data::unknown_text;
use serde_json::Value;
use std::rc::Rc;

const MARSHALLER: &str = "Temporal\\Internal\\Marshaller\\Meta\\";

pub(super) enum Field {
    Literal(String),
    Held(Place),
}

impl<'a> Compiler<'a> {
    pub(super) fn hydrate_arguments(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<()> {
        for (position, parameter) in initialization.handler.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            let given = initialization.arguments.get(position);
            if let (None, Some(default @ Expr { node: Node::New { .. }, .. }), Kind::Object) = (given, &parameter.default, declared.kind) {
                let value = self.expression(default, frame)?;
                self.write(&parameter.name, value, frame, &default.at)?;
                continue;
            }
            let (Some(class), Some(value)) = (declared.class.as_ref().filter(|_| declared.kind == Kind::Object), given) else {
                continue;
            };
            if value.is_null() && declared.nullable {
                continue;
            }
            let Some(place) = self.place(&parameter.name, frame) else {
                continue;
            };
            self.source = if initialization.constructs { "\"arguments\"" } else { "\"signals\" or \"updates\"" };
            self.hydrate(class, value, &format!("argument ${}", parameter.name), &place, &parameter.at, frame)?;
        }

        Ok(())
    }

    pub(super) fn hydrate_result(&mut self, class: &str, operation: &str, promise: &Place, into: &Place, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let end = self.next(frame, at);
        let values = match self.types.results(operation) {
            [] => crate::model::object_alternatives(self.types, class, self.types.breadth())?,
            values => values.to_vec(),
        };
        let given = format!("promises[Origin({}, {})].value", self.state(), self.load_promise(promise));
        self.store(into, &format!("{}.{given}", self.state()), at)?;
        let first = self.next(frame, at);
        self.branch(&format!("HasObject({})", self.load(into)), &end, &first, &first, at)?;
        for value in values.iter().filter(|value| !value.is_null()) {
            let (then, otherwise) = (self.next(frame, at), self.next(frame, at));
            let test = format!("{} = {}", self.load(into), tla::literal(value));
            self.branch(&test, &then, &otherwise, &then, at)?;
            self.source = "\"results\"";
            self.hydrate(class, value, &format!("result of {operation}"), into, at, frame)?;
            let state = self.state();
            self.step(&format!("[{state} EXCEPT !.promises[Origin({state}, {})].value = {}]", self.load_promise(promise), self.load(into)), at)?;
            self.jump(&end, &otherwise, at)?;
        }

        self.jump(&end, &end, at)
    }

    pub(super) fn hydrate(&mut self, class: &str, value: &Value, owner: &str, id: &Place, at: &At, frame: &Rc<Frame>) -> Result<String> {
        let option = self.source;
        let empty = serde_json::Map::new();
        let object = match value {
            Value::Object(object) => object,
            Value::Array(items) if items.is_empty() => &empty,
            _ => {
                let shape = format!("{option} with a JSON object for the {owner}");
                return Err(Error::refused(at, format!("The JSON value of the {owner} is not an object of the class {class}"), &Action::Give(&shape)));
            }
        };
        let lineage = self.project.lineage(class)?;
        let properties = self.project.properties(class)?;
        let is_marshalled = |attributes: &[crate::ast::Attribute]| attributes.iter().any(|attribute| attribute.name.starts_with(MARSHALLER));
        if lineage.iter().any(|class| is_marshalled(&class.attributes)) || properties.iter().any(|property| is_marshalled(&property.attributes)) {
            return unsupported(at, format_args!("marshalling attribute of the class {class}"));
        }
        let mut fields = vec![];
        for property in properties {
            if self.types.property(class, &property.name)?.is_static() {
                continue;
            }
            let name = &property.name;
            let field = match (object.get(name).filter(|_| property.is_public), &property.default) {
                (Some(given), _) => self.fit(class, &property, property.hint.as_ref(), given, at, frame)?,
                (None, Some(default)) => Field::Literal(self.default_value(&property, default)?),
                (None, None) if property.hint.is_none() => Field::Literal(NULL.into()),
                (None, None) => {
                    let shape = format!("{option} with the property {name} in the JSON object of the {owner}, for example {{\"{name}\": <value>}}");
                    if let Some((_, _, read)) = self.read.iter().find(|(other, field, _)| field == name && self.related(other, class)) {
                        let reason = format!("Unsupported read of the property {class}::${name} that the JSON value of the {owner} does not set");
                        return Err(Error::refused(read, reason, &Action::Give(&shape)));
                    }
                    self.unset.push((class.into(), name.clone(), shape));
                    Field::Literal(NULL.into())
                }
            };
            fields.push((property.name, field));
        }
        let fields: Vec<_> = fields
            .into_iter()
            .map(|(name, field)| {
                let value = self.held(&field);
                (name, value)
            })
            .collect();
        self.call_into("new", vec![("fields", tla::fields(&fields))], id, frame, at)
    }

    fn fit(&mut self, class: &str, property: &crate::ast::Property, hint: Option<&Hint>, value: &Value, at: &At, frame: &Rc<Frame>) -> Result<Field> {
        let name = &property.name;
        let shape = format!("{} with a value of the type of {class}::${name}", self.source);
        let refused = || Err(Error::refused(at, format!("The property {class}::${name} does not accept the JSON value {value}"), &Action::Give(&shape)));
        let literal = Field::Literal(tla::literal(value));
        let is_float = match hint {
            Some(Hint::Name(kind)) if kind == "float" => value.is_number(),
            Some(Hint::Name(kind)) => kind == "mixed" && value.is_f64(),
            other => other.is_none() && value.is_f64(),
        };
        if is_float {
            self.assume_unknown(&format!("the float in the property {class}::${name}"), at);
            self.types.learn_property(class, property, Type::opaque("float"))?;
            return Ok(Field::Literal(OPAQUE.into()));
        }
        let declared = self.types.declared(property.hint.as_ref())?;
        if holds_unknown(value) && declared.kind != Kind::Object {
            self.types.learn_property(class, property, if is_unknown(value) { unknown_text(&declared) } else { of_value(value) })?;
            return Ok(literal);
        }
        let fits = match (hint, value) {
            (None, _) => check_type(&self.types.property(class, name)?, &of_value(value), at).is_ok(),
            (Some(Hint::Name(kind)), _) if kind == "mixed" => check_type(&self.types.property(class, name)?, &of_value(value), at).is_ok(),
            (Some(Hint::Nullable(_)), Value::Null) => true,
            (Some(Hint::Nullable(inner)), _) => return self.fit(class, property, Some(inner), value, at, frame),
            (Some(Hint::Name(kind)), _) => match kind.as_str() {
                "int" => value.is_i64(),
                "string" => value.is_string(),
                "bool" => value.is_boolean(),
                "true" => value == &Value::Bool(true),
                "false" => value == &Value::Bool(false),
                "array" if value.is_null() => return Ok(Field::Literal(tla::sequence([]))),
                "array" => value.is_array() || value.is_object(),
                _ => match self.project.find(kind)? {
                    Some(enumeration) if enumeration.kind == ClassKind::Enum => {
                        let scalar = value.is_string() || value.is_i64();
                        return match self
                            .case(kind, value)?
                            .or_else(|| scalar.then(|| self.project.cases(kind).ok()?.into_iter().find(|case| case.get("value") == Some(value))).flatten())
                        {
                            Some(case) => Ok(Field::Literal(tla::literal(&case))),
                            None => refused(),
                        };
                    }
                    Some(nested) if nested.kind == ClassKind::Class && self.types.named(kind)?.kind == Kind::Object => {
                        let nested = if value.is_null() { Value::Object(serde_json::Map::new()) } else { value.clone() };
                        let place = self.slot(frame, "object");
                        self.hydrate(kind, &nested, &format!("property {class}::${name}"), &place, at, frame)?;
                        return Ok(Field::Held(place));
                    }
                    _ => return unsupported(at, format_args!("property {class}::${name} of the type {kind} in an argument")),
                },
            },
            (Some(Hint::Union(members)), _) => {
                let mut fitting = 0;
                for member in members {
                    fitting += usize::from(match member {
                        Hint::Name(kind) if kind == "int" => value.is_i64(),
                        Hint::Name(kind) if kind == "string" => value.is_string(),
                        Hint::Name(kind) if kind == "bool" => value.is_boolean(),
                        Hint::Name(kind) if kind == "array" => value.is_array() || value.is_object(),
                        _ => return unsupported(at, format_args!("property {class}::${name} of a union type in an argument")),
                    });
                }
                fitting == 1
            }
            (Some(Hint::Object | Hint::Other | Hint::Generic(..) | Hint::Shape(_)), _) => {
                return unsupported(at, format_args!("property {class}::${name} of a union type in an argument"));
            }
        };

        if fits && tla::without_floats(value) != *value {
            return unsupported(at, format_args!("float in the array of the property {class}::${name}"));
        }
        if !fits {
            return refused();
        }
        if self.types.declared(property.hint.as_ref())?.kind == Kind::Array {
            self.types.learn_elements(property, of_value(value));
        }

        Ok(literal)
    }

    pub(super) fn related(&self, first: &str, second: &str) -> bool {
        self.project.is_a(first, second).unwrap_or(true) || self.project.is_a(second, first).unwrap_or(true)
    }
}
