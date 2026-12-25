use super::Breadth;
use super::alternatives::{Facts, bool, int, null, split};
use twa_ir::graph::{Constant, Float, Name};
use twa_php::declaration::{ClassKind, Type, Visibility};
use twa_php::index::class::Property;
use twa_php::index::source::Origin;
use twa_php::index::value::Value;

const MOST_CASES: usize = 4;
const DEEPEST: usize = 8;

impl Facts<'_> {
    pub fn first(&self, name: &str, hint: Option<&Type>) -> Option<Value> {
        self.nested(name, hint, 0)
    }

    pub fn object(&self, class: &Name) -> Option<Value> {
        self.nested_object(class, 0)
    }

    fn nested(&self, name: &str, hint: Option<&Type>, depth: usize) -> Option<Value> {
        let (hint, is_nullable) = split(hint?);
        let value = match hint {
            Type::Null | Type::Void => null(),
            Type::Bool | Type::True => bool(true),
            Type::False => bool(false),
            Type::Int => int(1),
            Type::Float => Value::Constant(Constant::Float(Float(1.0))),
            Type::Text => Value::text(name),
            Type::Array if self.breadth == Breadth::Pairs => self.breadth.list(),
            Type::Array => Value::Array([].into()),
            Type::Class(class) if self.is_enum(class) => self.cases(class).into_iter().next()?,
            Type::Class(class) if depth < DEEPEST => self.nested_object(class, depth)?,
            _ => return None,
        };

        Some(if is_nullable { null() } else { value })
    }

    fn nested_object(&self, class: &Name, depth: usize) -> Option<Value> {
        let class = self.index.class(class).ok()?;
        let is_own = self.index.unit_of(&class).is_some_and(|unit| unit.origin == Origin::Project);
        if !is_own || class.declaration.kind != ClassKind::Class {
            return None;
        }
        let mut arguments = vec![];
        for property in class.instance_properties().into_values() {
            arguments.push((Some(property.name.clone()), self.property_value(property, depth)?));
        }

        Some(Value::Object { class: class.name().clone(), arguments })
    }

    fn property_value(&self, property: &Property, depth: usize) -> Option<Value> {
        let hint = property.hint.as_ref().map(|hint| property.scope.hint(hint));
        match property.default {
            Some(default) => Some(self.index.typed_value(default, hint.as_ref(), &property.scope)),
            None if property.flags.visibility == Visibility::Public => self.nested(&property.name, hint.as_ref(), depth + 1),
            None => Some(Value::Unknown("a value of a property that is not public".into())),
        }
    }

    pub fn is_enum(&self, class: &Name) -> bool {
        self.index.class(class).is_ok_and(|class| class.declaration.kind == ClassKind::Enum)
    }

    pub fn cases(&self, class: &Name) -> Vec<Value> {
        let Ok(class) = self.index.class(class) else { return vec![] };
        let cases = class.constants.values().filter(|constant| constant.is_case);
        let mut cases: Vec<_> = cases.map(|case| Value::Case { class: class.name().clone(), name: case.name.clone() }).collect();
        if cases.len() > MOST_CASES {
            cases.drain(1..cases.len() - 1);
        }

        cases
    }
}
