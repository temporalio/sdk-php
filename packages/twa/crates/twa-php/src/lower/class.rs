use super::check::Target;
use super::function::Head;
use super::{Builder, Context, name};
use crate::declaration::{
    Alias, ClassDeclaration, ClassKind, ConstantDeclaration, Declaration, Flags, Parameter, Precedence, PropertyDeclaration, Shape, Type,
};
use crate::late::ClassReference;
use mago_span::HasSpan;
use mago_syntax::cst::{
    AnonymousClass, AttributeList, Class, ClassLikeConstant, ClassLikeMember, Enum, EnumCase, EnumCaseItem, Extends, Identifier, Implements, Interface, Method,
    MethodBody, Trait, TraitUse, TraitUseAdaptation, TraitUseMethodReference, TraitUseSpecification,
};
use std::rc::Rc;
use twa_ir::graph::{Line, Name, Operand};

pub struct Heading<'e, 'a> {
    name: Name,
    kind: ClassKind,
    flags: Flags,
    line: Line,
    offset: u32,
    is_anonymous: bool,
    parent: Option<Name>,
    interfaces: Vec<Name>,
    backing: Option<Type>,
    members: &'e [ClassLikeMember<'a>],
    attributes: &'e [AttributeList<'a>],
}

impl Builder<'_, '_> {
    pub fn class_heading<'e, 'a>(&self, class: &'e Class<'a>) -> Heading<'e, 'a> {
        Heading {
            flags: self.flags(class.modifiers.as_slice()),
            parent: self.parent(class.extends.as_ref()),
            interfaces: self.implemented(class.implements.as_ref()),
            ..self.heading(&class.class, self.unit.declared(&class.name), ClassKind::Class, class.members.as_slice(), class.attribute_lists.as_slice())
        }
    }

    pub fn interface_heading<'e, 'a>(&self, class: &'e Interface<'a>) -> Heading<'e, 'a> {
        Heading {
            interfaces: class.extends.iter().flat_map(|extends| self.names_of(extends.types.iter())).collect(),
            ..self.heading(&class.interface, self.unit.declared(&class.name), ClassKind::Interface, class.members.as_slice(), class.attribute_lists.as_slice())
        }
    }

    pub fn trait_heading<'e, 'a>(&self, class: &'e Trait<'a>) -> Heading<'e, 'a> {
        self.heading(&class.r#trait, self.unit.declared(&class.name), ClassKind::Trait, class.members.as_slice(), class.attribute_lists.as_slice())
    }

    pub fn enum_heading<'e, 'a>(&self, class: &'e Enum<'a>) -> Heading<'e, 'a> {
        Heading {
            interfaces: self.implemented(class.implements.as_ref()),
            backing: class.backing_type_hint.as_ref().map(|backing| self.unit.hint(&backing.hint)),
            ..self.heading(&class.r#enum, self.unit.declared(&class.name), ClassKind::Enum, class.members.as_slice(), class.attribute_lists.as_slice())
        }
    }

    fn heading<'e, 'a>(
        &self,
        keyword: &impl HasSpan,
        name: Name,
        kind: ClassKind,
        members: &'e [ClassLikeMember<'a>],
        attributes: &'e [AttributeList<'a>],
    ) -> Heading<'e, 'a> {
        Heading {
            name,
            kind,
            flags: Flags::default(),
            line: self.unit.line(keyword),
            offset: keyword.span().start.offset,
            is_anonymous: false,
            parent: None,
            interfaces: vec![],
            backing: None,
            members,
            attributes,
        }
    }

    pub fn hoist_class(&mut self, heading: Heading) {
        let (line, offset) = (heading.line, heading.offset);
        let class = self.class(heading);
        let is_simple = class.interfaces.is_empty() && class.traits.is_empty() && class.kind != ClassKind::Enum;
        self.unit.classes.borrow_mut().insert(offset, class.clone());
        if is_simple && !self.has_text(&class) {
            self.declare(Declaration::EarlyClass(class), None, line);
        }
    }

    fn has_text(&self, class: &ClassDeclaration) -> bool {
        class.methods.iter().any(|method| self.unit.function(*method).routine.name.eq_ignore_ascii_case("__tostring"))
    }

    pub fn declare_class(&mut self, heading: Heading) {
        let line = heading.line;
        let known = self.unit.classes.borrow_mut().remove(&heading.offset);
        let class = known.unwrap_or_else(|| self.class(heading));
        self.declare(Declaration::Class(class), None, line);
    }

    pub fn anonymous_class(&mut self, class: &AnonymousClass) -> Operand {
        let line = self.unit.line(class);
        let parent = self.parent(class.extends.as_ref());
        let interfaces = self.implemented(class.implements.as_ref());
        let index = self.unit.anonymous.replace(self.unit.anonymous.get() + 1);
        let prefix = parent.as_ref().or(interfaces.first()).map_or("class", |name| name);
        let name: Name = format!("{prefix}@anonymous\0{}:{line}${index:x}", self.unit.path).into();
        let declaration = self.class(Heading {
            flags: self.flags(class.modifiers.as_slice()),
            is_anonymous: true,
            parent,
            interfaces,
            ..self.heading(class, name.clone(), ClassKind::Class, class.members.as_slice(), class.attribute_lists.as_slice())
        });
        self.declare(Declaration::Class(declaration), None, line);

        self.new_anonymous(ClassReference::Named(name), class.argument_list.as_ref(), line)
    }

    fn parent(&self, extends: Option<&Extends>) -> Option<Name> {
        extends.and_then(|extends| self.names_of(extends.types.iter()).next())
    }

    fn implemented(&self, implements: Option<&Implements>) -> Vec<Name> {
        implements.into_iter().flat_map(|implements| self.names_of(implements.types.iter())).collect()
    }

    fn names_of<'e, 'a: 'e>(&self, names: impl Iterator<Item = &'e Identifier<'a>>) -> impl Iterator<Item = Name> {
        names.map(|name| self.unit.resolved(name))
    }

    fn class(&self, heading: Heading) -> Rc<ClassDeclaration> {
        let is_trait = heading.kind == ClassKind::Trait;
        let context = Context { class: Some(heading.name.clone()), is_trait, has_parent: heading.parent.is_some(), ..Context::default() };
        let builder = Builder::new(self.unit, context, Shape::Value, false);
        let mut class = ClassDeclaration {
            attributes: self.attributes(heading.attributes),
            name: heading.name,
            kind: heading.kind,
            flags: heading.flags,
            path: self.unit.path.clone(),
            line: heading.line,
            is_anonymous: heading.is_anonymous,
            parent: heading.parent,
            interfaces: heading.interfaces,
            traits: vec![],
            aliases: vec![],
            precedences: vec![],
            backing: heading.backing,
            constants: vec![],
            properties: vec![],
            methods: vec![],
        };
        for member in heading.members {
            match member {
                ClassLikeMember::TraitUse(item) => builder.trait_use(item, &mut class),
                ClassLikeMember::Constant(constant) => builder.class_constants(constant, &mut class.constants),
                ClassLikeMember::Property(property) => builder.property(property, &mut class.properties),
                ClassLikeMember::EnumCase(case) => class.constants.push(builder.case(case)),
                ClassLikeMember::Method(method) => builder.method(method, &mut class),
            }
        }

        builder.check_class(&class);
        builder.check_attributes(&class.attributes, Target::Class);

        Rc::new(class)
    }

    fn class_constants(&self, constant: &ClassLikeConstant, result: &mut Vec<ConstantDeclaration>) {
        for item in constant.items.iter() {
            let hint = constant.hint.as_ref().map(|hint| self.hint(hint));
            let value = Some(self.value_routine(item.value));
            if let Some(hint) = hint.as_ref().filter(|hint| has_no_value(hint)) {
                let message = format!("Class constant {}::{} cannot have type {hint}", self.class_name(), name(item.name.value));
                self.unit.fatal(self.unit.line(item), message);
            }
            let attributes = self.attributes(constant.attribute_lists.as_slice());
            self.check_constant_value(&name(item.name.value), value, hint.as_ref(), self.unit.line(item));
            self.check_attributes(&attributes, Target::ClassConstant);
            result.push(ConstantDeclaration {
                name: name(item.name.value),
                flags: self.flags(constant.modifiers.as_slice()),
                hint,
                value,
                is_case: false,
                attributes,
            });
        }
    }

    fn case(&self, case: &EnumCase) -> ConstantDeclaration {
        let (item, value) = match &case.item {
            EnumCaseItem::Unit(item) => (&item.name, None),
            EnumCaseItem::Backed(item) => (&item.name, Some(self.value_routine(item.value))),
        };

        ConstantDeclaration {
            name: name(item.value),
            flags: Flags::default(),
            hint: None,
            value,
            is_case: true,
            attributes: self.attributes(case.attribute_lists.as_slice()),
        }
    }

    fn method(&self, method: &Method, class: &mut ClassDeclaration) {
        let method_name = name(method.name.value);
        let body = match &method.body {
            MethodBody::Abstract(_) => None,
            MethodBody::Concrete(block) => Some(block.statements.as_slice()),
        };
        let mut flags = self.flags(method.modifiers.as_slice());
        flags.is_abstract |= body.is_none();
        self.check_magic(&method_name, flags.visibility, self.unit.line(&method.function));
        let implicit_result = method_name.eq_ignore_ascii_case("__tostring").then_some(Type::Text);
        let head = Head {
            name: method_name.clone(),
            shape: Shape::Method,
            flags,
            line: self.unit.line(&method.function),
            end_line: self.unit.end_line(method),
            returns_reference: method.ampersand.is_some(),
            parameters: Some(&method.parameter_list),
            result: method.return_type_hint.as_ref().map(|result| self.hint(&result.hint)).or(implicit_result),
            attributes: method.attribute_lists.as_slice(),
            implicit: None,
        };
        let context = Context { function: Some(method_name), ..self.context.clone() };
        let function = self.routine(head, context, |builder| builder.statements(body.unwrap_or_default()));
        let signature = self.unit.function(function).signature.clone();
        self.check_attributes(&signature.attributes, Target::Method);
        class.properties.extend(signature.parameters.iter().filter_map(promoted));
        class.methods.push(function);
    }

    fn check_trait_names<'e, 'a: 'e>(&self, names: impl Iterator<Item = &'e Identifier<'a>>) {
        for identifier in names {
            let written = name(identifier.value());
            if matches!(&*written.to_ascii_lowercase(), "static" | "self" | "parent") {
                self.unit.fatal(self.unit.line(identifier), format!("Cannot use \"{written}\" as trait name, as it is reserved"));
            }
        }
    }

    fn trait_use(&self, item: &TraitUse, class: &mut ClassDeclaration) {
        class.traits.extend(self.names_of(item.trait_names.iter()));
        self.check_trait_names(item.trait_names.iter());
        let specification = match &item.specification {
            TraitUseSpecification::Abstract(_) => return,
            TraitUseSpecification::Concrete(specification) => specification,
        };
        for adaptation in specification.adaptations.iter() {
            match adaptation {
                TraitUseAdaptation::Precedence(precedence) => {
                    self.check_trait_names(precedence.trait_names.iter().chain([&precedence.method_reference.trait_name]));
                    class.precedences.push(Precedence {
                        class: self.unit.trait_name(&precedence.method_reference.trait_name),
                        method: name(precedence.method_reference.method_name.value),
                        excluded: precedence.trait_names.iter().map(|name| self.unit.trait_name(name)).collect(),
                    });
                }
                TraitUseAdaptation::Alias(alias) => {
                    let (owner, method) = match &alias.method_reference {
                        TraitUseMethodReference::Identifier(method) => (None, method),
                        TraitUseMethodReference::Absolute(reference) => (Some(self.unit.trait_name(&reference.trait_name)), &reference.method_name),
                    };
                    class.aliases.push(Alias {
                        class: owner,
                        method: name(method.value),
                        alias: alias.alias.as_ref().map(|alias| name(alias.value)),
                        flags: alias.modifier.as_ref().map(|modifier| self.flags(std::slice::from_ref(modifier))),
                    });
                }
            }
        }
    }
}

pub fn has_no_value(hint: &Type) -> bool {
    match hint {
        Type::Callable | Type::Void | Type::Never => true,
        Type::Nullable(inner) => has_no_value(inner),
        Type::Union(members) => members.iter().any(has_no_value),
        _ => false,
    }
}

fn promoted(parameter: &Parameter) -> Option<PropertyDeclaration> {
    Some(PropertyDeclaration {
        name: parameter.name.clone(),
        flags: parameter.promoted?,
        hint: parameter.hint.clone(),
        default: None,
        hooks: parameter.hooks.clone(),
        is_promoted: true,
        is_virtual: parameter.is_virtual,
        attributes: parameter.attributes.clone(),
    })
}
