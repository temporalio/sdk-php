mod access;
mod composition;
mod constants;
mod methods;
mod open;
mod properties;
mod relatives;
mod signature;

use super::object::title;
use super::{Engine, Outcome};
use crate::host::Stop;
use twa_php::declaration::{ClassDeclaration, ClassKind};
use twa_php::index::class::Class;
use twa_php::index::missing::Gap;

pub fn kind_word(kind: ClassKind) -> &'static str {
    match kind {
        ClassKind::Class => "class",
        ClassKind::Interface => "interface",
        ClassKind::Trait => "trait",
        ClassKind::Enum => "enum",
    }
}

fn capital(kind: ClassKind) -> &'static str {
    match kind {
        ClassKind::Class => "Class",
        ClassKind::Interface => "Interface",
        ClassKind::Trait => "Trait",
        ClassKind::Enum => "Enum",
    }
}

impl Engine<'_> {
    pub fn check_class(&mut self, class: &Class) -> Outcome<()> {
        if let Some(Gap::Class { missing, .. }) = class.gaps.iter().find(|gap| matches!(gap, Gap::Class { .. })) {
            return Err(self.unknown("Class", missing.to_string()));
        }
        self.check_methods(class)?;
        self.check_constants(class)?;
        self.check_properties(class)?;
        self.check_enum(class)?;

        self.check_abstract(class)
    }

    fn class_fatal(&mut self, declaration: &ClassDeclaration, message: String) -> Stop {
        self.fatal_at(message, &declaration.path, declaration.line)
    }

    fn differs(&mut self, class: &Class, member: &str, first: &str, second: &str) -> Stop {
        let message = format!(
            "{} and {second} define the same {member} in the composition of {}. However, the definition differs and is considered incompatible. Class was composed",
            title(first),
            title(class.name())
        );

        self.class_fatal(&class.declaration, message)
    }
}
