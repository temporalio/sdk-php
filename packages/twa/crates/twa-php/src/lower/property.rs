use super::check::Target;
use super::class::has_no_value;
use super::function::Head;
use super::{Builder, Context, name};
use crate::declaration::{Flags, Parameter, PropertyDeclaration, Shape, Type, Visibility};
use crate::late::{Instruction, Place};
use mago_syntax::cst::{Modifier, Property, PropertyHook, PropertyHookBody, PropertyHookConcreteBody, PropertyItem};
use std::cell::Cell;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Link, Name, Operand};

impl Builder<'_, '_> {
    pub fn property(&self, property: &Property, result: &mut Vec<PropertyDeclaration>) {
        let (modifiers, hint) = match property {
            Property::Plain(property) => (&property.modifiers, &property.hint),
            Property::Hooked(property) => (&property.modifiers, &property.hint),
        };
        let flags = self.flags(modifiers.as_slice());
        let line = self.unit.line(property);
        let attributes = match property {
            Property::Plain(property) => self.of_property(property.items.first()).attributes(property.attribute_lists.as_slice()),
            Property::Hooked(property) => self.of_property(Some(&property.item)).attributes(property.attribute_lists.as_slice()),
        };
        self.check_attributes(&attributes, Target::Property);
        let hint = hint.as_ref().map(|hint| self.hint(hint));
        if hint.as_ref().is_some_and(has_late) {
            self.unit.unknown(line, "PHP does not accept static as the type of a property");
        }
        match property {
            Property::Plain(property) => {
                for item in property.items.iter() {
                    let (name, default) = self.property_item(item);
                    if let Some(hint) = hint.as_ref().filter(|hint| has_no_value(hint)) {
                        self.unit.fatal(line, format!("Property {}::${name} cannot have type {hint}", self.class_name()));
                    }
                    self.check_property_default(&name, default, hint.as_ref(), line);
                    result.push(PropertyDeclaration {
                        name,
                        flags,
                        hint: hint.clone(),
                        default,
                        hooks: vec![],
                        is_promoted: false,
                        is_virtual: false,
                        attributes: attributes.clone(),
                    });
                }
            }
            Property::Hooked(property) => {
                let (name, default) = self.property_item(&property.item);
                self.check_property_default(&name, default, hint.as_ref(), line);
                let (hooks, uses_backing) = self.hooks(&name, hint.as_ref(), property.hook_list.hooks.as_slice());
                result.push(PropertyDeclaration { name, flags, hint, default, hooks, is_promoted: false, is_virtual: !uses_backing, attributes });
            }
        }
    }

    fn property_item(&self, item: &PropertyItem) -> (Name, Option<FunctionId>) {
        let value = match item {
            PropertyItem::Abstract(_) => None,
            PropertyItem::Concrete(concrete) => Some(self.of_property(Some(item)).value_routine(concrete.value)),
        };

        (property_name(item), value)
    }

    fn of_property(&self, item: Option<&PropertyItem>) -> Self {
        let context = Context { property: item.map(property_name), ..self.context.clone() };

        Builder::new(self.unit, context, Shape::Value, false)
    }

    pub fn hooks(&self, property: &Name, hint: Option<&Type>, hooks: &[PropertyHook]) -> (Vec<FunctionId>, bool) {
        let uses_backing = Rc::new(Cell::new(false));
        let routines = hooks.iter().map(|hook| self.hook(property, hint, hook, &uses_backing)).collect();

        (routines, uses_backing.get())
    }

    fn hook(&self, property: &Name, hint: Option<&Type>, hook: &PropertyHook, uses_backing: &Rc<Cell<bool>>) -> FunctionId {
        let line = self.unit.line(hook);
        let kind = name(hook.name.value).to_ascii_lowercase();
        let is_set = kind == "set";
        let full: Name = format!("${property}::{kind}").into();
        let context = Context { function: Some(full.clone()), property: Some(property.clone()), uses_backing: uses_backing.clone(), ..self.context.clone() };
        let value = Parameter {
            name: "value".into(),
            hint: hint.cloned(),
            is_optional: false,
            variadic: false,
            by_reference: false,
            promoted: None,
            hooks: vec![],
            is_virtual: false,
            attributes: vec![],
        };
        let head = Head {
            name: full,
            shape: Shape::Method,
            flags: Flags { is_abstract: matches!(hook.body, PropertyHookBody::Abstract(_)), ..self.flags(hook.modifiers.as_slice()) },
            line,
            end_line: self.unit.end_line(hook),
            returns_reference: hook.ampersand.is_some(),
            parameters: hook.parameter_list.as_ref(),
            result: if is_set { Some(Type::Void) } else { hint.cloned() },
            attributes: hook.attribute_lists.as_slice(),
            implicit: (is_set && hook.parameter_list.is_none()).then_some(value),
        };

        self.routine(head, context, |builder| match &hook.body {
            PropertyHookBody::Abstract(_) => {}
            PropertyHookBody::Concrete(PropertyHookConcreteBody::Block(block)) => builder.statements(block.statements.as_slice()),
            PropertyHookBody::Concrete(PropertyHookConcreteBody::Expression(body)) if is_set => {
                let value = builder.expression(body.expression);
                let place = Place::slot(builder.slot("this".into())).with(Link::Field(Operand::text(property.as_bytes())));
                uses_backing.set(true);
                builder.emit(Instruction::Store(place, value), line);
            }
            PropertyHookBody::Concrete(PropertyHookConcreteBody::Expression(body)) => builder.return_value(body.expression),
        })
    }

    pub fn flags(&self, modifiers: &[Modifier]) -> Flags {
        let mut flags = Flags::default();
        for modifier in modifiers {
            match modifier {
                Modifier::Public(_) => show(&mut flags, Visibility::Public),
                Modifier::Protected(_) => show(&mut flags, Visibility::Protected),
                Modifier::Private(_) => show(&mut flags, Visibility::Private),
                Modifier::PublicSet(_) => flags.write_visibility = Some(Visibility::Public),
                Modifier::ProtectedSet(_) => flags.write_visibility = Some(Visibility::Protected),
                Modifier::PrivateSet(_) => flags.write_visibility = Some(Visibility::Private),
                Modifier::Static(_) => flags.is_static = true,
                Modifier::Final(_) => flags.is_final = true,
                Modifier::Abstract(_) => flags.is_abstract = true,
                Modifier::Readonly(_) => flags.is_readonly = true,
            }
        }

        flags
    }
}

fn property_name(item: &PropertyItem) -> Name {
    let variable = match item {
        PropertyItem::Abstract(item) => &item.variable,
        PropertyItem::Concrete(item) => &item.variable,
    };

    name(variable.name.strip_prefix(b"$").unwrap_or(variable.name))
}

fn has_late(hint: &Type) -> bool {
    match hint {
        Type::Late => true,
        Type::Nullable(inner) => has_late(inner),
        Type::Union(members) => members.iter().any(has_late),
        _ => false,
    }
}

fn show(flags: &mut Flags, visibility: Visibility) {
    flags.visibility = visibility;
    flags.has_visibility = true;
}
