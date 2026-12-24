use super::Lowering;
use super::source::text;
use crate::ast::{Function, Hint, Kind, Shape, Statement};
use mago_syntax::cst::{self, PropertyHookBody, PropertyHookConcreteBody};

pub fn getter_name(property: &str) -> String {
    format!("${property}::get")
}

pub fn has_body(hooks: &cst::PropertyHookList) -> bool {
    hooks.hooks.iter().any(|hook| matches!(hook.body, PropertyHookBody::Concrete(_)))
}

impl Lowering<'_> {
    pub(super) fn getter(&self, scope: &str, property: &str, hint: Option<&Hint>, hooks: &cst::PropertyHookList) -> Option<Function> {
        let hook = hooks.hooks.iter().find(|hook| text(hook.name.value).eq_ignore_ascii_case("get"))?;
        let PropertyHookBody::Concrete(source) = &hook.body else { return None };
        let at = self.at(hook);
        let body = match source {
            PropertyHookConcreteBody::Block(block) => self.body(block.statements.as_slice(), &[]),
            PropertyHookConcreteBody::Expression(source) => {
                vec![Statement { at: at.clone(), kind: Kind::Return(Some(self.expression(source.expression))) }]
            }
        };

        Some(Function {
            at,
            shape: Shape::Method,
            name: getter_name(property),
            scope: scope.into(),
            attributes: vec![],
            parameters: vec![],
            uses: vec![],
            result: hint.cloned(),
            doc_result: None,
            templates: vec![],
            reference: None,
            body,
            is_abstract: false,
            is_static: false,
            is_public: true,
            is_private: false,
            pairs: None,
        })
    }
}
