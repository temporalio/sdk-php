use super::body::{Body, DefaultValue, Found, Parsed, Unit};
use super::file::{Scan, text};
use mago_syntax::cst;
use mago_syntax::walker::Walker;
use std::collections::HashMap;
use std::rc::Rc;

impl<'ast, 'arena> Walker<'ast, 'arena, Parsed> for Scan<'_> {
    fn walk_class(&self, class: &'ast cst::Class<'arena>, parsed: &mut Parsed) {
        let parent = class.extends.iter().flat_map(|extends| extends.types.iter()).next().map(|name| self.class_name(name));
        let interfaces = class.implements.iter().flat_map(|implements| implements.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&class.name, parent, interfaces, &class.members, parsed);
    }

    fn walk_interface(&self, interface: &'ast cst::Interface<'arena>, parsed: &mut Parsed) {
        let interfaces = interface.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&interface.name, None, interfaces, &interface.members, parsed);
    }

    fn walk_trait(&self, item: &'ast cst::Trait<'arena>, parsed: &mut Parsed) {
        self.unit(&item.name, None, vec![], &item.members, parsed);
    }

    fn walk_enum(&self, item: &'ast cst::Enum<'arena>, parsed: &mut Parsed) {
        let interfaces = item.implements.iter().flat_map(|implements| implements.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&item.name, None, interfaces, &item.members, parsed);
    }

    fn walk_function(&self, function: &'ast cst::Function<'arena>, parsed: &mut Parsed) {
        let name = text(self.names.get(&function.name));
        let mut found = Found::default();
        self.walk_block(&function.body, &mut found);
        self.report_unread(&function.parameter_list, &function.body, &mut found);
        let mut body = self.body(&name, vec![], found, false);
        body.defaults = self.defaults(&function.parameter_list);
        parsed.functions.push(body);
    }
}

impl<'a> Scan<'a> {
    pub(super) fn unit(
        &self,
        name: &cst::LocalIdentifier,
        parent: Option<String>,
        interfaces: Vec<String>,
        members: &cst::Sequence<cst::ClassLikeMember>,
        parsed: &mut Parsed,
    ) {
        let name = text(self.names.get(name));
        let scan = Scan { owner: Some(&name), ..*self };
        let mut unit = Unit {
            name: name.clone(),
            parent,
            traits: vec![],
            adaptations: HashMap::new(),
            interfaces,
            methods: vec![],
            concrete: HashMap::new(),
            properties: HashMap::new(),
            stubs: HashMap::new(),
        };
        for member in members.iter() {
            match member {
                cst::ClassLikeMember::Method(method) => scan.method_member(method, &mut unit),
                cst::ClassLikeMember::Property(property) => scan.property_member(property, &mut unit),
                cst::ClassLikeMember::TraitUse(used) => scan.trait_use(used, &mut unit),
                _ => {}
            }
        }
        for body in unit.methods.iter().filter(|body| !body.is_abstract) {
            unit.concrete.entry(body.method.to_ascii_lowercase()).or_insert_with(|| body.clone());
        }
        parsed.units.push(unit);
    }

    fn trait_use(&self, used: &cst::TraitUse, unit: &mut Unit) {
        unit.traits.extend(used.trait_names.iter().map(|name| self.class_name(name)));
        let cst::TraitUseSpecification::Concrete(spec) = &used.specification else { return };
        let source = |reference: &cst::Identifier| {
            let name = used.trait_names.iter().find(|item| item.value().eq_ignore_ascii_case(reference.value()));
            self.class_name(name.unwrap_or(reference))
        };
        for rule in spec.adaptations.iter() {
            let (alias, source, method) = match rule {
                cst::TraitUseAdaptation::Precedence(rule) => {
                    let original = &rule.method_reference;
                    (&original.method_name, Some(source(&original.trait_name)), &original.method_name)
                }
                cst::TraitUseAdaptation::Alias(rule) => {
                    let Some(alias) = &rule.alias else { continue };
                    match &rule.method_reference {
                        cst::TraitUseMethodReference::Identifier(method) => (alias, None, method),
                        cst::TraitUseMethodReference::Absolute(original) => (alias, Some(source(&original.trait_name)), &original.method_name),
                    }
                }
            };
            unit.adaptations.insert(text(alias.value).to_ascii_lowercase(), (source, text(method.value)));
        }
    }

    fn property_member(&self, property: &cst::Property, unit: &mut Unit) {
        let (hint, items) = match property {
            cst::Property::Plain(plain) => (&plain.hint, plain.items.iter().collect::<Vec<_>>()),
            cst::Property::Hooked(hooked) => (&hooked.hint, vec![&hooked.item]),
        };
        for item in items {
            let variable = match item {
                cst::PropertyItem::Abstract(item) => &item.variable,
                cst::PropertyItem::Concrete(item) => &item.variable,
            };
            if matches!(property, cst::Property::Hooked(_)) {
                let mut found = Found::default();
                self.walk_property(property, &mut found);
                unit.methods.push(Rc::new(self.body(&String::from_utf8_lossy(variable.name), vec![], found, false)));
            }
            let class = hint.as_ref().and_then(|hint| self.hint(hint));
            unit.properties.insert(String::from_utf8_lossy(&variable.name[1..]).into_owned(), class);
        }
    }

    fn method_member(&self, method: &cst::Method, unit: &mut Unit) {
        let scan = Scan { parameters: Some(&method.parameter_list), ..*self };
        let mut found = Found::default();
        for parameter in method.parameter_list.parameters.iter() {
            if !parameter.modifiers.is_empty() {
                let class = parameter.hint.as_ref().and_then(|hint| self.hint(hint));
                unit.properties.insert(String::from_utf8_lossy(&parameter.variable.name[1..]).into_owned(), class);
            }
        }
        if let cst::MethodBody::Concrete(block) = &method.body {
            scan.walk_block(block, &mut found);
            scan.report_unread(&method.parameter_list, block, &mut found);
        }
        unit.stubs.extend(found.stubs.drain());
        for (property, callback) in found.stored.drain(..) {
            unit.methods.push(Rc::new(scan.body(&property, vec![], callback, false)));
        }
        let attributes = self.attributes(&method.attribute_lists);
        let is_abstract = matches!(method.body, cst::MethodBody::Abstract(_));
        let mut body = scan.body(&String::from_utf8_lossy(method.name.value), attributes, found, is_abstract);
        body.defaults = scan.defaults(&method.parameter_list);
        body.is_private = method.modifiers.iter().any(|modifier| matches!(modifier, cst::Modifier::Private(_)));
        unit.methods.push(Rc::new(body));
    }

    pub(super) fn body(&self, method: &str, attributes: Vec<String>, found: Found, is_abstract: bool) -> Body {
        Body {
            defaults: vec![],
            owner: self.owner.map(str::to_string),
            method: method.to_string(),
            name: match self.owner {
                Some(owner) => format!("{owner}::{method}"),
                None => method.to_string(),
            },
            file: self.path.to_string(),
            attributes,
            is_abstract,
            is_private: false,
            hits: found.hits,
            calls: found.calls,
        }
    }

    pub(super) fn defaults(&self, parameters: &cst::FunctionLikeParameterList) -> Vec<DefaultValue> {
        parameters
            .parameters
            .iter()
            .enumerate()
            .filter_map(|(index, parameter)| {
                let default = parameter.default_value.as_ref()?;
                let mut found = Found::default();
                self.walk_expression(default.value, &mut found);
                Some(DefaultValue { index, name: text(&parameter.variable.name[1..]), hits: found.hits, calls: found.calls })
            })
            .collect()
    }
}
