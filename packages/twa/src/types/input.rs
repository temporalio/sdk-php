use super::Types;
use super::bind::argument;
use super::declared::of_value;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::Type;
use crate::ast::Argument;
use crate::error::Result;
use serde_json::Value;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub(super) fn input_part(&self, input: &Type, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let unknown = |declared: Type| if self.has_unknown_input.get() || declared.kind == Kind::Mixed { Type::unknown(&declared) } else { declared };
        Ok(match (name, &input.values) {
            ("count", _) => unknown(Kind::Int.into()),
            ("isEmpty", _) => unknown(Kind::Bool.into()),
            ("getValues", Some(values)) => of_value(&Value::Array(values.to_vec())),
            ("getValues", None) => Type::opaque("array"),
            (_, values) => {
                let declared = self.payload_type(arguments, environment)?;
                let index = argument(arguments, 0, "index").map(|index| self.project.evaluate(index, environment.constant_scope(index)));
                match (values, index) {
                    (None, Some(Ok(index))) if declared.kind == Kind::Mixed && !self.has_unknown_input.get() => {
                        let position = index.as_u64().map_or(usize::MAX, |index| index as usize);
                        let messages =
                            [&self.options.signals, &self.options.updates].into_iter().flat_map(crate::model::variants).map(|(_, values)| &values[..]);
                        let given = self.options.arguments.tuples().into_iter().map(|(_, values)| values).chain(messages);
                        given.filter_map(|values| values.get(position)).map(of_value).fold(Kind::Never.into(), Type::join)
                    }
                    (None, _) => Type { hides_null: true, ..unknown(declared) },
                    (Some(values), Some(Ok(index))) => match index.as_u64().and_then(|index| values.get(index as usize)) {
                        Some(value) if declared.kind == Kind::Mixed || value.is_null() => of_value(value),
                        Some(_) => declared,
                        None => Kind::Null.into(),
                    },
                    (Some(values), _) if declared.kind == Kind::Mixed => values.iter().map(of_value).fold(Kind::Never.into(), Type::join),
                    _ => declared,
                }
            }
        })
    }
}
