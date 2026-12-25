use super::calls::complete;
use super::members::{is_private, is_readonly};
use super::references::reference_parameters;
use super::source::text;
use super::{Functions, Lowering};
use crate::ast::{Alias, Class, ClassKind, Constant, Node, Visibility};
use crate::callable_place::ClassPlaces;
use crate::parser::references::hidden_methods;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{self, Modifier};
use std::collections::HashMap;
use std::rc::Rc;

pub const ANONYMOUS: &str = "@anonymous";

impl Lowering<'_> {
    pub(super) fn classes(&self, statements: &[cst::Statement], result: &mut Vec<Class>, functions: &mut Functions) {
        for statement in statements {
            match statement {
                cst::Statement::Namespace(namespace) => {
                    *self.imports.borrow_mut() = (namespace.name.as_ref().map(|name| text(name.value())).unwrap_or_default(), HashMap::new());
                    match &namespace.body {
                        cst::NamespaceBody::Implicit(body) => self.classes(body.statements.as_slice(), result, functions),
                        cst::NamespaceBody::BraceDelimited(body) => self.classes(body.statements.as_slice(), result, functions),
                    }
                }
                cst::Statement::Use(statement) => {
                    let (prefix, items): (String, Vec<&cst::UseItem>) = match &statement.items {
                        cst::UseItems::Sequence(sequence) => (String::new(), sequence.items.iter().collect()),
                        cst::UseItems::MixedList(list) => (
                            format!("{}\\", text(list.namespace.value())),
                            list.items.iter().filter(|item| item.r#type.is_none()).map(|item| &item.item).collect(),
                        ),
                        _ => (String::new(), vec![]),
                    };
                    for item in items {
                        let name = format!("{prefix}{}", text(item.name.value())).trim_start_matches('\\').to_string();
                        let alias =
                            item.alias.as_ref().map_or_else(|| name.rsplit('\\').next().unwrap_or(&name).to_string(), |alias| text(alias.identifier.value));
                        self.imports.borrow_mut().1.insert(alias.to_ascii_lowercase(), name);
                    }
                }
                cst::Statement::Function(function) => functions.listed.push(self.function_name(function)),
                cst::Statement::If(condition) => self.conditional_functions(condition.body.statements(), &mut functions.conditional),
                cst::Statement::Class(class) => {
                    let parents = class.extends.iter().flat_map(|extends| extends.types.iter());
                    let interfaces = class.implements.iter().flat_map(|implements| implements.types.iter());
                    let parents = parents.chain(interfaces).map(|name| self.class_name(name)).collect();
                    let mut found = self.class(ClassKind::Class, class.span(), self.declared(&class.name), &class.attribute_lists, parents, &class.members);
                    found.base = class.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).next();
                    found.doc_methods = self.doc_methods(class);
                    found.is_abstract = class.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Abstract(_)));
                    found.is_final = class.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Final(_)));
                    found.is_readonly = is_readonly(&class.modifiers);
                    if found.is_readonly {
                        found.properties.iter_mut().for_each(|property| property.is_readonly = true);
                    }
                    result.push(found);
                }
                cst::Statement::Interface(interface) => {
                    let parents = interface.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).collect();
                    result.push(self.class(
                        ClassKind::Interface,
                        interface.span(),
                        self.declared(&interface.name),
                        &interface.attribute_lists,
                        parents,
                        &interface.members,
                    ));
                }
                cst::Statement::Enum(item) => {
                    result.push(self.class(ClassKind::Enum, item.span(), self.declared(&item.name), &item.attribute_lists, vec![], &item.members));
                }
                cst::Statement::Trait(item) => {
                    result.push(self.class(ClassKind::Trait, item.span(), self.declared(&item.name), &item.attribute_lists, vec![], &item.members));
                }
                _ => {}
            }
        }
    }

    fn declared(&self, name: &cst::LocalIdentifier) -> (String, u32) {
        (text(self.names.get(name)).trim_start_matches('\\').to_string(), self.at(name).line)
    }

    pub(super) fn anonymous(&self, item: &cst::AnonymousClass) -> Node {
        let given: Option<Vec<cst::Argument>> = item.argument_list.iter().flat_map(|list| list.arguments.iter()).map(complete).collect();
        let Some(given) = given else { return Node::Unsupported("partial application") };
        let arguments = self.arguments(&mut given.iter());
        let parents = item.extends.iter().flat_map(|extends| extends.types.iter());
        let interfaces = item.implements.iter().flat_map(|implements| implements.types.iter());
        let parents: Vec<String> = parents.chain(interfaces).map(|name| self.class_name(name)).collect();
        let at = self.at(item);
        let number = item.span().start.offset;
        let is_alone = !self.anonymous.borrow().iter().any(|(start, class)| *start != number && class.line == at.line);
        let place = if is_alone { format!("{}:{}", at.file, at.line) } else { format!("{}:{}#{number}", at.file, at.line) };
        let name = format!("{}{ANONYMOUS} {place}", parents.first().map_or("class", String::as_str));
        let (statics, unpacked) = (self.statics.take(), self.unpacked.take());
        let mut class = self.class(ClassKind::Class, item.span(), (name.clone(), at.line), &item.attribute_lists, parents, &item.members);
        (*self.statics.borrow_mut(), *self.unpacked.borrow_mut()) = (statics, unpacked);
        class.base = item.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).next();
        class.is_readonly = is_readonly(&item.modifiers);
        if class.is_readonly {
            class.properties.iter_mut().for_each(|property| property.is_readonly = true);
        }
        self.anonymous.borrow_mut().retain(|(start, _)| *start != number);
        self.anonymous.borrow_mut().push((number, class));

        Node::New { class: name, arguments }
    }

    pub(super) fn class(
        &self,
        kind: ClassKind,
        span: Span,
        (name, line): (String, u32),
        attributes: &cst::Sequence<cst::AttributeList>,
        parents: Vec<String>,
        members: &cst::Sequence<cst::ClassLikeMember>,
    ) -> Class {
        let mut class = Class {
            name,
            file: self.path.clone(),
            line,
            kind,
            attributes: self.attributes(attributes),
            parents,
            base: None,
            traits: vec![],
            methods: vec![],
            properties: vec![],
            constants: vec![],
            doc_methods: vec![],
            aliases: vec![],
            is_abstract: false,
            is_final: false,
            is_readonly: false,
            invalid: None,
        };
        let bodies: Vec<Span> = members
            .iter()
            .filter_map(|member| match member {
                cst::ClassLikeMember::Method(cst::Method { body: cst::MethodBody::Concrete(block), .. }) => Some(block.span()),
                _ => None,
            })
            .collect();
        class.invalid = self.first_invalid(&span, &bodies);
        *self.references.borrow_mut() = reference_parameters(members);
        let outer_callers = self.callers.take();
        let hidden = self.hidden.replace((class.name.clone(), hidden_methods(members)));
        let mut traits = vec![];
        let texts = members.iter().filter_map(|member| match member {
            cst::ClassLikeMember::Constant(constant) => Some(constant.items.iter()),
            _ => None,
        });
        let texts = texts
            .flatten()
            .map(|item| (text(item.name.value), self.expression(item.value)))
            .filter(|(_, value)| matches!(value.node, Node::String(_) | Node::Array(_)));
        let outer = self.texts.replace(texts.collect());
        for member in members.iter() {
            match member {
                cst::ClassLikeMember::Method(method) => class.methods.push(Rc::new(self.method(method, &class.name, &mut class.properties))),
                cst::ClassLikeMember::Property(property) => {
                    self.properties(property, &mut class.properties);
                    if let (cst::Property::Hooked(hooked), Some(declared)) = (property, class.properties.last()) {
                        class.methods.extend(self.getter(&class.name, &declared.name, declared.hint.as_ref(), &hooked.hook_list).map(Rc::new));
                    }
                }
                cst::ClassLikeMember::Constant(constant) => {
                    let hint = constant.hint.as_ref().map(|hint| self.hint(hint));
                    for item in constant.items.iter() {
                        class.constants.push(Constant {
                            name: text(item.name.value),
                            hint: hint.clone(),
                            value: Some(self.expression(item.value)),
                            is_case: false,
                            is_private: is_private(&constant.modifiers),
                        });
                    }
                }
                cst::ClassLikeMember::EnumCase(case) => class.constants.push(match &case.item {
                    cst::EnumCaseItem::Unit(item) => Constant { name: text(item.name.value), hint: None, value: None, is_case: true, is_private: false },
                    cst::EnumCaseItem::Backed(item) => {
                        Constant { name: text(item.name.value), hint: None, value: Some(self.expression(item.value)), is_case: true, is_private: false }
                    }
                }),
                cst::ClassLikeMember::TraitUse(item) => {
                    traits.extend(item.trait_names.iter().map(|name| self.class_name(name)));
                    if let cst::TraitUseSpecification::Concrete(specification) = &item.specification {
                        for adaptation in specification.adaptations.iter() {
                            match adaptation {
                                cst::TraitUseAdaptation::Alias(alias) => {
                                    let (source, method) = match &alias.method_reference {
                                        cst::TraitUseMethodReference::Identifier(method) => (None, method),
                                        cst::TraitUseMethodReference::Absolute(reference) => {
                                            (Some(self.adapted_trait(&reference.trait_name, item)), &reference.method_name)
                                        }
                                    };
                                    let name = text(alias.alias.as_ref().unwrap_or(method).value);
                                    let visibility = match alias.modifier {
                                        Some(Modifier::Public(_)) => Some(Visibility { is_public: true, is_private: false }),
                                        Some(Modifier::Protected(_)) => Some(Visibility { is_public: false, is_private: false }),
                                        Some(Modifier::Private(_)) => Some(Visibility { is_public: false, is_private: true }),
                                        _ => None,
                                    };
                                    class.aliases.push(Alias { source, method: text(method.value), name, visibility });
                                }
                                cst::TraitUseAdaptation::Precedence(precedence) => {
                                    let source = Some(self.adapted_trait(&precedence.method_reference.trait_name, item));
                                    let method = text(precedence.method_reference.method_name.value);
                                    class.aliases.push(Alias { source, name: method.clone(), method, visibility: None });
                                }
                            }
                        }
                    }
                }
            }
        }
        let uses_traits = !traits.is_empty();
        class.traits.clone_from(&traits);
        traits.append(&mut class.parents);
        class.parents = traits;
        let callers = ClassPlaces::of(&class, uses_traits).callers();
        if !callers.is_empty() {
            *self.callers.borrow_mut() = callers;
            let methods = members.iter().filter_map(|member| match member {
                cst::ClassLikeMember::Method(method) => Some(Rc::new(self.method(method, &class.name, &mut vec![]))),
                _ => None,
            });
            class.methods = methods.collect();
        }
        *self.callers.borrow_mut() = outer_callers;
        *self.hidden.borrow_mut() = hidden;

        *self.texts.borrow_mut() = outer;

        class
    }

    fn adapted_trait(&self, name: &cst::Identifier, used: &cst::TraitUse) -> String {
        let known = used.trait_names.iter().find(|used| used.value().eq_ignore_ascii_case(name.value()));

        self.class_name(known.unwrap_or(name))
    }
}
