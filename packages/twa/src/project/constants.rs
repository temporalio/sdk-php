use super::Project;
use crate::ast::{At, ClassKind, Constant, Expr, Hint, Node, Operator};
use crate::error::{Error, Nesting, Result};
use serde_json::Value;

pub const NOT_CONSTANT: &str = "The expression is not constant";

impl Project {
    pub fn evaluate(&self, expression: &Expr, class: &str) -> Result<Value> {
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(&expression.at)) };
        Ok(match &expression.node {
            Node::Null => Value::Null,
            Node::Bool(value) => (*value).into(),
            Node::Int(value) => (*value).into(),
            Node::String(value) => value.clone().into(),
            Node::Negate(value) => match self.evaluate(value, class)?.as_i64() {
                Some(value) => value.checked_neg().ok_or_else(|| Error::at(&expression.at, format!("The negation of {value} gives a float in PHP")))?.into(),
                None => return Err(Error::at(&expression.at, NOT_CONSTANT)),
            },
            Node::Binary(operator, left, right) => {
                let (left, right) = (self.evaluate(left, class)?, self.evaluate(right, class)?);
                match (operator, left.as_i64(), right.as_i64()) {
                    (Operator::Add, Some(left), Some(right)) => Some(left.checked_add(right).map_or((left as f64 + right as f64).into(), Value::from)),
                    (Operator::Subtract, Some(left), Some(right)) => Some(left.checked_sub(right).map_or((left as f64 - right as f64).into(), Value::from)),
                    (Operator::Divide, Some(left), Some(right)) if left.checked_rem(right) == Some(0) => left.checked_div(right).map(Value::from),
                    (Operator::Modulo, Some(left), Some(right)) => left.checked_rem(right).map(Value::from),
                    (Operator::Power, Some(left), Some(right)) => u32::try_from(right).ok().and_then(|right| left.checked_pow(right)).map(Value::from),
                    (Operator::BitAnd, Some(left), Some(right)) => Some((left & right).into()),
                    (Operator::BitOr, Some(left), Some(right)) => Some((left | right).into()),
                    (Operator::BitXor, Some(left), Some(right)) => Some((left ^ right).into()),
                    (Operator::ShiftLeft, Some(left), Some(right)) => u32::try_from(right).ok().map(|right| left.checked_shl(right).unwrap_or(0).into()),
                    (Operator::ShiftRight, Some(left), Some(right)) => u32::try_from(right).ok().map(|right| (left >> right.min(63)).into()),
                    (Operator::Multiply, Some(left), Some(right)) => Some(left.checked_mul(right).map_or((left as f64 * right as f64).into(), Value::from)),
                    _ => None,
                }
                .ok_or_else(|| Error::at(&expression.at, NOT_CONSTANT))?
            }
            Node::ClassConstant { class: owner, name } => {
                let owner = if owner == "self" || owner == "static" { class } else { owner };
                if name == "class" { owner.into() } else { self.constant(&expression.at, owner, name)? }
            }
            Node::Array(items) if items.iter().flatten().all(|item| item.key.is_none()) => {
                items.iter().flatten().map(|item| self.evaluate(&item.value, class)).collect::<Result<_>>()?
            }
            Node::Array(items) => {
                let mut fields = serde_json::Map::new();
                for item in items.iter().flatten() {
                    let key = item.key.as_ref().map(|key| self.evaluate(key, class)).transpose()?;
                    let key = match key {
                        Some(Value::String(key)) => key,
                        Some(Value::Number(key)) => key.to_string(),
                        _ => return Err(Error::at(&expression.at, "Unsupported array with implicit and explicit keys")),
                    };
                    fields.insert(key, self.evaluate(&item.value, class)?);
                }
                fields.into()
            }
            _ => return Err(Error::at(&expression.at, NOT_CONSTANT)),
        })
    }

    pub fn cases(&self, class: &str) -> Result<Vec<Value>> {
        let mut cases = vec![];
        for constant in self.class(class)?.constants.iter().filter(|constant| constant.is_case) {
            cases.push(self.case(constant, class)?);
        }

        Ok(cases)
    }

    fn case(&self, constant: &Constant, class: &str) -> Result<Value> {
        Ok(match &constant.value {
            Some(value) => serde_json::json!({ "name": constant.name, "value": self.evaluate(value, class)? }),
            None => serde_json::json!({ "name": constant.name }),
        })
    }

    pub fn is_case(&self, class: &str, name: &str) -> Result<bool> {
        Ok(self
            .find(class)?
            .is_some_and(|found| found.kind == ClassKind::Enum && found.constants.iter().any(|constant| constant.is_case && constant.name == name)))
    }

    pub fn text(&self, expression: &Expr, class: &str) -> Result<String> {
        match self.evaluate(expression, class)? {
            Value::String(value) => Ok(value),
            _ => Err(Error::at(&expression.at, "The expression is not a constant string")),
        }
    }

    pub(super) fn constant(&self, at: &At, class: &str, name: &str) -> Result<Value> {
        let lineage = self.scopes(class)?;
        let constants = lineage.iter().flat_map(|(scope, class)| class.constants.iter().map(move |constant| (scope, class, constant)));
        let named: Vec<_> = constants.filter(|(_, _, constant)| constant.name == name).collect();
        let is_inherited = |scope: &str, constant: &Constant| !constant.is_private || lineage.first().is_some_and(|(first, _)| first == scope);
        match named.iter().find(|(scope, _, constant)| is_inherited(scope, constant)).map(|(_, class, constant)| (class, *constant)) {
            Some((owner, constant)) if constant.is_case => self.case(constant, &owner.name),
            Some((owner, Constant { value: Some(value), hint, .. })) => {
                let key = format!("{}::{name}", owner.name);
                let result = self.visit(&key, || Error::at(at, format!("The constant {key} refers to itself")), || self.evaluate(value, &owner.name))?;
                match hint.as_ref().is_none_or(|hint| holds(hint, &result)) {
                    true => Ok(result),
                    false => Err(Error::at(at, format!("Unsupported value of the typed constant {key} that does not fit its type"))),
                }
            }
            Some((_, Constant { value: None, .. })) => Ok(name.into()),
            None if let Some((scope, ..)) = named.first() => {
                Err(Error::at(at, format!("Unsupported use of the private constant {scope}::{name} in the class {class}")))
            }
            None => Err(Error::at(at, format!("The constant {class}::{name} does not exist"))),
        }
    }
}

pub fn has_late_constant(expression: &Expr) -> bool {
    expression.any(&mut |node| matches!(node, Node::ClassConstant { class, .. } if class == "static"))
}

fn holds(hint: &Hint, value: &Value) -> bool {
    match hint {
        Hint::Name(name) => match name.as_str() {
            "mixed" => true,
            "int" => value.is_i64(),
            "float" => value.is_number(),
            "string" => value.is_string(),
            "bool" => value.is_boolean(),
            "true" => value == &Value::Bool(true),
            "false" => value == &Value::Bool(false),
            "null" => value.is_null(),
            "array" => value.is_array() || value.is_object(),
            _ => false,
        },
        Hint::Nullable(inner) => value.is_null() || holds(inner, value),
        Hint::Union(members) => members.iter().any(|member| holds(member, value)),
        Hint::Object | Hint::Generic(..) | Hint::Shape(_) | Hint::Other => false,
    }
}
