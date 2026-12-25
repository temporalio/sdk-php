use super::super::object::title;
use super::super::{Engine, Outcome};
use super::capital;
use std::rc::Rc;
use twa_php::declaration::{ClassKind, Visibility};
use twa_php::index::class::{Class, Method};
use twa_php::index::scope::Scope;

const ENUM_MAGIC: [&str; 14] = [
    "__construct",
    "__destruct",
    "__clone",
    "__get",
    "__set",
    "__unset",
    "__isset",
    "__toString",
    "__debugInfo",
    "__serialize",
    "__unserialize",
    "__sleep",
    "__wakeup",
    "__set_state",
];

impl Engine<'_> {
    pub(super) fn check_enum(&mut self, class: &Class) -> Outcome<()> {
        if class.declaration.kind != ClassKind::Enum {
            return Ok(());
        }
        let name = title(class.name());
        if class.properties.len() > 1 + usize::from(class.declaration.backing.is_some()) {
            return Err(self.class_fatal(&class.declaration, format!("Enum {name} cannot include properties")));
        }
        match ENUM_MAGIC.iter().find(|magic| class.methods.contains_key(&*magic.to_ascii_lowercase())) {
            Some(magic) => Err(self.class_fatal(&class.declaration, format!("Enum {name} cannot include magic method {magic}"))),
            None => Ok(()),
        }
    }

    pub(super) fn check_abstract(&mut self, class: &Class) -> Outcome<()> {
        let declaration = &class.declaration;
        if declaration.path.is_empty() || matches!(declaration.kind, ClassKind::Interface | ClassKind::Trait) {
            return Ok(());
        }
        let is_open = |method: &Method| {
            let is_own = || method.flags.visibility == Visibility::Private && Rc::ptr_eq(&method.scope, &class.scope);

            method.flags.is_abstract && (!declaration.flags.is_abstract || is_own())
        };
        let titled = |method: &Method| is_open(method).then(|| format!("{}::{}", title(&method.scope.class), method.name));
        let titled_hook = |hook: Method| titled(&Method { scope: scope_of(class, &hook), ..hook });
        let hooks = class.properties.values().flat_map(|property| self.hooks(property)).flatten();
        let open: Vec<_> = class.methods.values().filter_map(|method| titled(method)).chain(hooks.filter_map(titled_hook)).collect();
        if open.is_empty() {
            return Ok(());
        }
        let plural = if open.len() > 1 { "s" } else { "" };
        let (kind, name, count) = (capital(declaration.kind), title(class.name()), open.len());
        let names = open[..count.min(3)].join(", ") + if count > 3 { ", ..." } else { "" };
        let message = match declaration.flags.is_abstract || declaration.kind == ClassKind::Enum {
            true => format!("{kind} {name} must implement {count} abstract private method{plural} ({names})"),
            false => {
                format!(
                    "{kind} {name} contains {count} abstract method{plural} and must therefore be declared abstract or implement the remaining methods ({names})"
                )
            }
        };

        Err(self.class_fatal(declaration, message))
    }
}

fn scope_of(class: &Class, hook: &Method) -> Rc<Scope> {
    let has_hook = |known: &&Rc<Class>| known.properties.values().any(|property| [property.get, property.set].contains(&Some(hook.function)));
    let source = class.parent.iter().chain(&class.interfaces).find(has_hook);

    source.map_or_else(|| class.scope.clone(), |source| scope_of(source, hook))
}
