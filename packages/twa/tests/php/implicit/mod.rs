mod conversion;
mod generator;
mod hook;
mod iteration;
mod offset;
mod promise;
mod property;
mod text;
mod unknown;

use crate::project::colours;
use twa::graph::Colour;

fn check(code: &str, expected: &[(&str, Colour)]) {
    let is_expected = |name: &str| expected.iter().any(|(expected, _)| *expected == name);
    let mut found = colours(&[("app.php", code)]);
    found.retain(|(name, _)| is_expected(name));
    let expected: Vec<_> = expected
        .iter()
        .map(|(name, colour)| (name.to_string(), *colour))
        .collect();
    assert_eq!(found, expected);
}
