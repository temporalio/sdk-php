use super::body::{Call, Found};
use super::file::{Scan, text};
use super::rule::Rule;
use crate::php::SHARED_STATE;
use mago_syntax::cst;

pub(super) const RULE: Rule = Rule { reason: SHARED_STATE, variables: &["$GLOBALS"], ..Rule::NONE };

impl<'a> Scan<'a> {
    pub(super) fn write(&self, target: &cst::Expression, found: &mut Found) {
        match target {
            cst::Expression::Variable(cst::Variable::Direct(var)) => {
                if let Some(property) = found.references.get(&text(var.name)) {
                    self.hit(var, property.clone(), SHARED_STATE, found);
                }
            }
            cst::Expression::Access(cst::Access::Property(_)) => found.calls.push(Call::Effect),
            cst::Expression::Access(cst::Access::StaticProperty(access)) => self.hit(access, self.source(access), SHARED_STATE, found),
            cst::Expression::ArrayAccess(access) => self.write(access.array, found),
            cst::Expression::ArrayAppend(append) => self.write(append.array, found),
            cst::Expression::Array(array) => self.write_elements(&array.elements, found),
            cst::Expression::List(list) => self.write_elements(&list.elements, found),
            _ => {}
        }
    }

    pub(super) fn write_elements(&self, elements: &cst::TokenSeparatedSequence<cst::ArrayElement>, found: &mut Found) {
        for element in elements.iter() {
            match element {
                cst::ArrayElement::KeyValue(item) => self.write(item.value, found),
                cst::ArrayElement::Value(item) => self.write(item.value, found),
                _ => {}
            }
        }
    }
}
