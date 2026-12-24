use super::Types;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::Type;
use crate::ast::Argument;
use crate::error::Result;
use std::rc::Rc;

pub struct KeyRead {
    pub operator: &'static str,
    pub kind: Type,
}

impl Types<'_> {
    pub fn key_read(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<KeyRead>> {
        let (operator, kind) = match name {
            "array_key_first" => ("FirstKey", Type::data_mix()),
            "array_key_last" => ("LastKey", Type::data_mix()),
            "array_is_list" => ("IsList", Kind::Bool.into()),
            _ => return Ok(None),
        };
        let [array] = arguments else { return Ok(None) };
        let array = self.of(&array.value, environment)?;

        Ok(match array.kind {
            Kind::Never => Some(KeyRead { operator, kind: array }),
            Kind::Array if !array.nullable => Some(KeyRead { operator, kind }),
            _ => None,
        })
    }
}
