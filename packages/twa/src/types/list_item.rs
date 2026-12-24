use super::Types;
use super::kind::Kind;
use super::shape::Type;
use crate::error::Result;

impl Type {
    pub(crate) fn data_mix() -> Self {
        Self { mixes_data: true, ..Kind::Mixed.into() }
    }

    pub(super) fn is_known_data(&self) -> bool {
        match (self.kind, &self.element) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null, _) => true,
            (Kind::Mixed, _) => self.mixes_data,
            (Kind::Array, element) => element.as_ref().is_none_or(|element| element.is_known_data()),
            _ => false,
        }
    }
}

impl Types<'_> {
    pub(super) fn is_item(&self, kind: &Type) -> Result<bool> {
        if let (Kind::Array, Some(keys)) = (kind.kind, &kind.keys) {
            return keys.iter().try_fold(true, |fits, (_, value)| Ok(fits && self.is_item(value)?));
        }

        Ok(kind.kind == Kind::Enum || kind.is_known_data() || self.is_value(kind)?)
    }
}
