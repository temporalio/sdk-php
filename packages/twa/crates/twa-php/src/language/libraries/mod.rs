mod carbon;
mod carbon_interval;
mod config;
mod identifiers;
mod logger;
mod trap;
mod webmozart;

use super::functions::Fact;

struct Library {
    classes: &'static [&'static str],
    signatures: &'static [&'static str],
    facts: &'static [Fact],
}

const LIBRARIES: [&Library; 7] =
    [&carbon::LIBRARY, &carbon_interval::LIBRARY, &config::LIBRARY, &identifiers::LIBRARY, &logger::LIBRARY, &trap::LIBRARY, &webmozart::LIBRARY];

pub fn classes() -> impl Iterator<Item = &'static str> {
    LIBRARIES.iter().flat_map(|library| library.classes).copied()
}

pub fn has_class(name: &str) -> bool {
    classes().any(|line| line.split('\t').next().is_some_and(|class| class.eq_ignore_ascii_case(name)))
}

pub fn signatures() -> impl Iterator<Item = &'static str> {
    LIBRARIES.iter().flat_map(|library| library.signatures).copied().chain(carbon::signatures()).chain(carbon_interval::signatures())
}

pub fn facts() -> impl Iterator<Item = &'static [Fact]> {
    LIBRARIES.iter().map(|library| library.facts)
}

pub fn family(name: &str) -> String {
    carbon::family(&carbon_interval::family(name))
}

pub fn shared_name(class: &str) -> &str {
    if class.to_ascii_lowercase().starts_with("carbon\\traits\\") { "carbon\\carboninterface" } else { class }
}
