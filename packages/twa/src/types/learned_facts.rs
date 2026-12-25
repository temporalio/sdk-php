use super::Types;
use super::kind::Kind;
use super::shape::Type;

const READ_BACK: &str = "read back ";
const DETAILS: &str = "current details";

impl<'a> Types<'a> {
    pub fn read_back(&self, field: &str) {
        self.learn(format!("{READ_BACK}{field}"), Kind::Bool.into(), Type::opaque("bool"));
    }

    pub fn is_read_back(&self, field: &str) -> bool {
        self.unknown.borrow().contains_key(&format!("{READ_BACK}{field}"))
    }

    pub fn details(&self) -> Type {
        self.unknown.borrow().get(DETAILS).cloned().unwrap_or_else(|| Kind::String.into())
    }

    pub fn learn_details(&self, details: Type) {
        self.learn(DETAILS.into(), Kind::String.into(), details);
    }
}
