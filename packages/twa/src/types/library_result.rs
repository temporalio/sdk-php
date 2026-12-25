use super::Kind;
use super::Type;
use super::Types;
use crate::ast::expression::Argument;
use crate::error::Error;
use crate::error::Result;
use crate::php::facts;
use crate::types::function::declared_result;

impl Types<'_> {
    pub(super) fn safe_function(&self, name: &str, arguments: &[Argument], types: &[Type]) -> Result<Type> {
        let handles = arguments.iter().zip(types).find(|(_, kind)| kind.kind != Kind::Opaque && !self.is_sortable(kind).unwrap_or(false));
        if let Some((argument, _)) = handles.filter(|_| facts(name).gives_elements()) {
            return Err(Error::at(&argument.value.at, format!("Unsupported {name}() of an array with values that are not data")));
        }

        Ok(declared_result(name))
    }
}
