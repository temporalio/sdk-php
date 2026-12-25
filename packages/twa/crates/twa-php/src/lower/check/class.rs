use super::super::Builder;
use crate::declaration::{ClassDeclaration, ClassKind, Signature, Type, Visibility};
use twa_ir::graph::Line;

const ENUM_MAGIC: [&str; 14] = [
    "__construct",
    "__destruct",
    "__clone",
    "__sleep",
    "__wakeup",
    "__set_state",
    "__get",
    "__set",
    "__isset",
    "__unset",
    "__tostring",
    "__debuginfo",
    "__serialize",
    "__unserialize",
];

const MUST_BE_PUBLIC: [&str; 14] = [
    "__get",
    "__set",
    "__isset",
    "__unset",
    "__call",
    "__callstatic",
    "__invoke",
    "__sleep",
    "__wakeup",
    "__serialize",
    "__unserialize",
    "__set_state",
    "__tostring",
    "__debuginfo",
];

impl Builder<'_, '_> {
    pub fn check_class(&self, class: &ClassDeclaration) {
        for constant in &class.constants {
            if constant.name.eq_ignore_ascii_case("class") {
                self.unit.fatal(class.line, "A class constant must not be called 'class'; it is reserved for class name fetching");
            }
            if constant.flags.is_final && constant.flags.visibility == Visibility::Private {
                let owner = self.class_name();
                self.unit.fatal(class.line, format!("Private constant {owner}::{} cannot be final as it is not visible to other classes", constant.name));
            }
        }
        if class.is_anonymous && class.flags.is_final {
            self.unit.fatal(class.line, "Cannot use the final modifier on an anonymous class");
        }
        for method in &class.methods {
            let function = self.unit.function(*method);
            self.check_method(class, &function.routine.name, &function.signature);
        }
    }

    fn check_method(&self, class: &ClassDeclaration, name: &str, signature: &Signature) {
        let title = self.class_name();
        if class.kind == ClassKind::Interface && signature.flags.is_final {
            self.unit.fatal(signature.line, format!("Interface method {title}::{name}() must not be final"));
        }
        if class.kind == ClassKind::Enum && ENUM_MAGIC.contains(&&*name.to_ascii_lowercase()) {
            self.unit.fatal(signature.line, format!("Enum {title} cannot include magic method {name}"));
        }
        let is_constructor = name.eq_ignore_ascii_case("__construct");
        if signature.flags.is_final && signature.flags.visibility == Visibility::Private && !is_constructor {
            self.unit.notice(signature.line, "Warning", "Private methods cannot be final as they are never overridden by other classes".into());
        }
    }

    pub fn check_magic(&self, name: &str, visibility: Visibility, line: Line) {
        if visibility != Visibility::Public && MUST_BE_PUBLIC.contains(&&*name.to_ascii_lowercase()) {
            let message = format!("The magic method {}::{name}() must have public visibility", self.class_name());
            self.unit.notice(line, "Warning", message);
        }
    }

    pub fn check_generator(&self, result: Option<&Type>, line: Line) {
        if let Some(result) = result.filter(|result| self.is_generator && !accepts_generator(result)) {
            self.unit.fatal(line, format!("Generator return type must be a supertype of Generator, {result} given"));
        }
    }
}

fn accepts_generator(hint: &Type) -> bool {
    match hint {
        Type::Mixed | Type::Object | Type::Iterable => true,
        Type::Class(name) => ["generator", "iterator", "traversable"].contains(&&*name.to_ascii_lowercase()),
        Type::Nullable(inner) => accepts_generator(inner),
        Type::Union(members) => members.iter().any(accepts_generator),
        _ => false,
    }
}
