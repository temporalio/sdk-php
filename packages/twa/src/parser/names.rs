use super::Lowering;
use super::source::text;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn class_name(&self, identifier: &cst::Identifier) -> String {
        let name = self.names.resolve(identifier).map_or_else(|| text(identifier.value()), text);

        name.trim_start_matches('\\').to_string()
    }

    pub(super) fn class_reference(&self, expression: &cst::Expression) -> Option<String> {
        match expression {
            cst::Expression::Identifier(identifier) => Some(self.class_name(identifier)),
            cst::Expression::ConstantAccess(access) => Some(self.class_name(&access.name)),
            cst::Expression::Self_(_) => Some("self".into()),
            cst::Expression::Static(_) => Some("static".into()),
            cst::Expression::Parent(_) => Some("parent".into()),
            _ => None,
        }
    }
}
