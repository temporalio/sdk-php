use super::object::{ClassConstant, Function, title};
use super::{Engine, Outcome};
use twa_php::declaration::Attribute;

const USER_DEPRECATED: i64 = 16384;

fn mark_of(attributes: &[Attribute]) -> Option<&Attribute> {
    attributes.iter().find(|attribute| attribute.name.eq_ignore_ascii_case("Deprecated"))
}

impl Engine<'_> {
    pub fn warn_deprecated(&mut self, function: &Function, name: &str) -> Outcome<()> {
        let Some(mark) = mark_of(&function.signature.attributes) else { return Ok(()) };
        self.check_plain(mark)?;
        let subject = match &function.owner {
            Some(owner) => format!("Method {}::{name}()", title(owner)),
            None => format!("Function {name}()"),
        };

        self.report(USER_DEPRECATED, &format!("{subject} is deprecated"))
    }

    pub fn warn_deprecated_constant(&mut self, constant: &ClassConstant) -> Outcome<()> {
        let Some(mark) = mark_of(&constant.attributes) else { return Ok(()) };
        if constant.is_warning.replace(true) {
            return Ok(());
        }
        let word = if constant.is_case { "Enum case" } else { "Constant" };
        let subject = format!("{word} {}::{}", title(&constant.owner), constant.name);
        self.check_plain(mark)?;
        let result = self.report(USER_DEPRECATED, &format!("{subject} is deprecated"));
        constant.is_warning.set(false);

        result
    }

    fn check_plain(&mut self, mark: &Attribute) -> Outcome<()> {
        if mark.arguments.is_empty() {
            return Ok(());
        }

        Err(self.unknown("Attribute", "a deprecation with a text"))
    }
}
