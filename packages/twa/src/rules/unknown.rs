use super::names::Names;
use super::rule::Expression;
use crate::compiler::{PROPERTY_ORIGIN, RESULT_ORIGIN};
use crate::tla;

pub const UNKNOWN_VALUE_ACTION: &str = "To check this rule, give the option \"engine\": \"run\".";

impl Names<'_> {
    pub(super) fn origin(&self, key: &str) -> &[String] {
        self.origins.and_then(|origins| origins.get(key)).map_or(&[], Vec::as_slice)
    }

    pub(super) fn value_origin(&self, expression: &Expression) -> &[String] {
        match expression {
            Expression::Property(path) => path.first().map_or(&[], |name| self.origin(&format!("{PROPERTY_ORIGIN}{name}"))),
            Expression::Result(_) => self.origin(RESULT_ORIGIN),
            _ => &[],
        }
    }
}

pub fn unknown_value(rule: &str) -> String {
    format!("The rule {rule} compares a value that the model does not know: ")
}

pub(super) fn unknown(rule: &str, part: &str, origin: &[String]) -> String {
    let source = match origin {
        [] => String::new(),
        places => format!(" The value comes from {}.", places.join(" or from ")),
    };
    tla::string(&format!("{}{part}.{source} {UNKNOWN_VALUE_ACTION}", unknown_value(rule)))
}
