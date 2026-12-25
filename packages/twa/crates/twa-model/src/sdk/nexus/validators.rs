use crate::sdk::effects::nothing;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::{Effect, Throws};
use twa_ir::graph::{Constant, Fold};
use twa_ir::value::Content;

const RESERVED: &[u8] = b"__temporal_";

pub const PRINTABLE: Method = validator("Temporal\\Nexus\\Validation\\PrintableAsciiValidator::assert", |constants| {
    valid(constants, |text| !text.is_empty() && text.iter().all(u8::is_ascii_graphic))
});

pub const NOT_RESERVED: Method =
    validator("Temporal\\Nexus\\Validation\\ReservedPrefixValidator::assert", |constants| valid(constants, |text| !text.starts_with(RESERVED)));

const fn validator(name: &'static str, fold: Fold) -> Method {
    Method { fold: Some(fold), ..Method::new(name, effect, Form::Assumed) }
}

fn valid(constants: &[Constant], is_valid: fn(&[u8]) -> bool) -> Option<Constant> {
    matches!(constants.first(), Some(Constant::Text(text)) if is_valid(text)).then_some(Constant::Null)
}

fn effect(_: &[Content]) -> Effect {
    Effect { throws: Throws::Classes(vec!["Temporal\\Nexus\\Exception\\InvalidArgumentException".into()]), ..nothing() }
}
