use super::super::Builder;
use crate::declaration::Attribute;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Class,
    Function,
    Method,
    Property,
    ClassConstant,
    Parameter,
    PromotedProperty,
}

impl Target {
    fn word(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Function => "function",
            Self::Method => "method",
            Self::Property => "property",
            Self::ClassConstant => "class constant",
            Self::Parameter | Self::PromotedProperty => "parameter",
        }
    }
}

fn allowed(name: &str) -> Option<&'static [Target]> {
    match &*name.to_ascii_lowercase() {
        "attribute" | "allowdynamicproperties" => Some(&[Target::Class]),
        "returntypewillchange" | "override" => Some(&[Target::Method]),
        "sensitiveparameter" => Some(&[Target::Parameter]),
        "deprecated" => Some(&[Target::Function, Target::Method, Target::ClassConstant]),
        _ => None,
    }
}

impl Builder<'_, '_> {
    pub fn check_attributes(&self, attributes: &[Attribute], target: Target) {
        for (position, attribute) in attributes.iter().enumerate() {
            self.check_names_of(attribute);
            let Some(allowed) = allowed(&attribute.name) else { continue };
            let place = if target == Target::PromotedProperty { Target::Parameter } else { target };
            if !allowed.contains(&place) {
                let words: Vec<_> = allowed.iter().map(|target| target.word()).collect();
                let message = format!("Attribute \"{}\" cannot target {} (allowed targets: {})", attribute.name, target.word(), words.join(", "));
                self.unit.fatal(attribute.line, message);
            }
            if attributes[..position].iter().any(|other| other.name.eq_ignore_ascii_case(&attribute.name)) {
                self.unit.fatal(attribute.line, format!("Attribute \"{}\" must not be repeated", attribute.name));
            }
        }
    }

    fn check_names_of(&self, attribute: &Attribute) {
        let names: Vec<_> = attribute.arguments.iter().filter_map(|(name, _)| name.as_ref()).collect();
        if let Some((_, name)) = names.iter().enumerate().find(|(position, name)| names[..*position].contains(name)) {
            self.unit.fatal(attribute.line, format!("Duplicate named parameter ${name}"));
        }
    }
}
