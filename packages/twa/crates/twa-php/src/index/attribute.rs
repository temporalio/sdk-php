use super::Index;
use super::scope::Scope;
use super::value::Value;
use crate::declaration::Attribute;
use twa_ir::graph::Name;

impl Index {
    pub fn attribute_arguments(&self, attribute: &Attribute, scope: &Scope) -> Vec<(Option<Name>, Value)> {
        attribute.arguments.iter().map(|(name, value)| (name.clone(), self.value(*value, scope))).collect()
    }
}
