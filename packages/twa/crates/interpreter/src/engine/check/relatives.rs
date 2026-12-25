use super::super::object::{Class, title};
use super::super::{Engine, Outcome};
use super::capital;
use std::rc::Rc;
use twa_php::declaration::{ClassDeclaration, ClassKind};

impl Engine<'_> {
    pub fn load_relatives(&mut self, declaration: &ClassDeclaration) -> Outcome<()> {
        for name in &declaration.traits {
            let message = match self.find_class(name, true)? {
                None => format!("Trait \"{name}\" not found"),
                Some(found) if found.kind() != ClassKind::Trait => {
                    format!("{} cannot use {} - it is not a trait", title(&declaration.name), found.name)
                }
                Some(_) => continue,
            };

            return Err(self.class_fatal(declaration, message));
        }
        let parent = declaration.parent.as_ref().map(|parent| self.dependency(parent, ClassKind::Class)).transpose()?;
        let mut interfaces = vec![];
        for name in &declaration.interfaces {
            interfaces.push(self.dependency(name, ClassKind::Interface)?);
        }
        if let Some(parent) = &parent {
            self.check_parent(declaration, parent)?;
        }
        self.check_interfaces(declaration, &interfaces)?;

        self.check_special(declaration, parent.into_iter().chain(interfaces).collect())
    }

    fn dependency(&mut self, name: &str, kind: ClassKind) -> Outcome<Rc<Class>> {
        match self.find_class(name, true)? {
            Some(class) => Ok(class),
            None => Err(self.error(format!("{} \"{name}\" not found", capital(kind)))),
        }
    }

    fn check_parent(&mut self, declaration: &ClassDeclaration, parent: &Class) -> Outcome<()> {
        let (name, other) = (title(&declaration.name), title(&parent.name));
        let flags = parent.linked.declaration.flags;
        let message = match parent.kind() {
            ClassKind::Interface => format!("Class {name} cannot extend interface {other}"),
            ClassKind::Trait => format!("Class {name} cannot extend trait {other}"),
            ClassKind::Enum => format!("Class {name} cannot extend final class {other}"),
            ClassKind::Class if flags.is_final => format!("Class {name} cannot extend final class {other}"),
            ClassKind::Class if flags.is_readonly != declaration.flags.is_readonly => {
                let kind = if flags.is_readonly { "readonly" } else { "non-readonly" };
                let first = if declaration.flags.is_readonly { "Readonly" } else { "Non-readonly" };

                format!("{first} class {name} cannot extend {kind} class {other}")
            }
            ClassKind::Class => return Ok(()),
        };

        Err(self.class_fatal(declaration, message))
    }

    fn check_interfaces(&mut self, declaration: &ClassDeclaration, interfaces: &[Rc<Class>]) -> Outcome<()> {
        let name = title(&declaration.name);
        for (position, interface) in interfaces.iter().enumerate() {
            let message = if interface.kind() != ClassKind::Interface {
                format!("{name} cannot implement {} - it is not an interface", interface.name)
            } else if interfaces[..position].iter().any(|known| Rc::ptr_eq(known, interface)) {
                format!("{} {name} cannot implement previously implemented interface {}", capital(declaration.kind), interface.name)
            } else {
                continue;
            };

            return Err(self.class_fatal(declaration, message));
        }

        Ok(())
    }

    fn check_special(&mut self, declaration: &ClassDeclaration, relatives: Vec<Rc<Class>>) -> Outcome<()> {
        if declaration.path.is_empty() || declaration.kind == ClassKind::Interface {
            return Ok(());
        }
        let has = |name: &str| relatives.iter().any(|known| known.is_named(name));
        let name = title(&declaration.name);
        let kind = capital(declaration.kind);
        let message = if has("Throwable") && !has("Exception") && !has("Error") {
            let advice = if declaration.kind == ClassKind::Enum { "" } else { ", extend Exception or Error instead" };

            Some(format!("{kind} {name} cannot implement interface Throwable{advice}"))
        } else if !declaration.flags.is_abstract && has("Traversable") && !has("Iterator") && !has("IteratorAggregate") {
            Some(format!("{kind} {name} must implement interface Traversable as part of either Iterator or IteratorAggregate"))
        } else if has("Iterator") && has("IteratorAggregate") {
            Some(format!("Class {name} cannot implement both Iterator and IteratorAggregate at the same time"))
        } else {
            None
        };
        let names_enum = declaration.interfaces.iter().any(|name| ["UnitEnum", "BackedEnum"].iter().any(|word| name.eq_ignore_ascii_case(word)));
        if names_enum || has("Serializable") {
            return Err(self.unknown("Class", "a class with a reserved interface"));
        }

        message.map_or(Ok(()), |message| Err(self.fatal_at(message, &"Unknown".into(), 0)))
    }
}
