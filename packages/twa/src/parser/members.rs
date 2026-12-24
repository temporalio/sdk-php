use super::doc::class_template;
use super::source::{text, variable};
use super::{Lowering, hook};
use crate::ast::{Function, Property, Shape};
use mago_syntax::cst::{self, Modifier};

impl Lowering<'_> {
    pub(super) fn properties(&self, property: &cst::Property, result: &mut Vec<Property>) {
        let (attributes, modifiers, hint, items, hooks) = match property {
            cst::Property::Plain(plain) => (&plain.attribute_lists, &plain.modifiers, &plain.hint, plain.items.iter().collect::<Vec<_>>(), None),
            cst::Property::Hooked(hooked) => (&hooked.attribute_lists, &hooked.modifiers, &hooked.hint, vec![&hooked.item], Some(&hooked.hook_list)),
        };
        for item in items {
            let (name, default) = match item {
                cst::PropertyItem::Abstract(item) => (item.variable.name, None),
                cst::PropertyItem::Concrete(item) => (item.variable.name, Some(self.expression(item.value))),
            };
            result.push(Property {
                at: self.at(property),
                name: variable(name),
                scope: String::new(),
                attributes: self.attributes(attributes),
                hint: hint.as_ref().map(|hint| self.hint(hint)),
                doc: self.doc(property).into_iter().find(|(tag, _)| tag == "@var").and_then(|(_, rest)| self.doc_type(&rest, &[]).map(|(hint, _)| hint)),
                default,
                is_public: is_public(modifiers),
                is_private: is_private(modifiers),
                is_static: modifiers.iter().any(|modifier| matches!(modifier, Modifier::Static(_))),
                is_readonly: is_readonly(modifiers),
                is_hooked: hooks.is_some(),
                has_hook_body: hooks.is_some_and(hook::has_body),
            });
        }
    }

    pub(super) fn method(&self, method: &cst::Method, scope: &str, properties: &mut Vec<Property>) -> Function {
        let parameters = self.parameters(&method.parameter_list);
        let doc = self.doc(method);
        for (parameter, source) in parameters.iter().zip(method.parameter_list.parameters.iter()) {
            if parameter.promoted {
                properties.push(Property {
                    at: parameter.at.clone(),
                    name: parameter.name.clone(),
                    scope: String::new(),
                    attributes: self.attributes(&source.attribute_lists),
                    hint: parameter.hint.clone(),
                    doc: self.promoted_doc(source, &doc, &parameter.name),
                    default: None,
                    is_public: is_public(&source.modifiers),
                    is_private: is_private(&source.modifiers),
                    is_static: false,
                    is_readonly: is_readonly(&source.modifiers),
                    is_hooked: source.hooks.is_some(),
                    has_hook_body: source.hooks.as_ref().is_some_and(hook::has_body),
                });
            }
        }
        let names: Vec<String> =
            doc.iter().filter(|(tag, _)| tag == "@template").filter_map(|(_, rest)| rest.split_whitespace().next().map(String::from)).collect();
        let doc_result = doc.iter().find(|(tag, _)| tag == "@return").and_then(|(_, rest)| self.doc_type(rest, &names)).map(|(hint, _)| hint);
        let mut templates = vec![];
        for (_, rest) in doc.iter().filter(|(tag, _)| tag == "@param") {
            if let Some((hint, rest)) = self.doc_type(rest, &names)
                && let Some(template) = class_template(&hint)
                && let Some(parameter) = rest.split_whitespace().next()
            {
                templates.push((template.to_string(), parameter.trim_start_matches('$').to_string()));
            }
        }
        self.statics.borrow_mut().clear();
        self.yielded_keys.borrow_mut().clear();
        let body = match &method.body {
            cst::MethodBody::Abstract(_) => None,
            cst::MethodBody::Concrete(block) => Some(self.body(block.statements.as_slice(), &parameters)),
        };

        let function = Function {
            at: self.at(&method.name),
            shape: Shape::Method,
            name: text(method.name.value),
            scope: scope.into(),
            attributes: self.attributes(&method.attribute_lists),
            parameters,
            uses: vec![],
            result: method.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
            doc_result,
            templates,
            reference: None,
            is_abstract: body.is_none(),
            is_static: method.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Static(_))),
            is_public: is_public(&method.modifiers),
            is_private: is_private(&method.modifiers),
            body: body.unwrap_or_default(),
            pairs: None,
        };

        Function { pairs: crate::prelude::listed(&function, &self.yielded_keys.borrow()), ..function }
    }
}

pub(super) fn is_private(modifiers: &cst::Sequence<Modifier>) -> bool {
    modifiers.iter().any(|modifier| matches!(modifier, Modifier::Private(_)))
}

pub(super) fn is_readonly(modifiers: &cst::Sequence<Modifier>) -> bool {
    modifiers.iter().any(|modifier| matches!(modifier, Modifier::Readonly(_)))
}

pub(super) fn is_public(modifiers: &cst::Sequence<Modifier>) -> bool {
    !modifiers.iter().any(|modifier| matches!(modifier, Modifier::Private(_) | Modifier::Protected(_)))
}
