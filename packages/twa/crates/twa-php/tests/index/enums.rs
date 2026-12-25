use crate::project::php;
use twa_ir::graph::Constant;
use twa_php::index::value::Value;

const SUIT: &str = "enum Suit: string { case Hearts = 'H'; case Spades = 'S'; const Wild = self::Spades; const TEXT = self::Hearts->value; }";

#[test]
fn a_case_is_a_constant() {
    let class = php(SUIT).found("Suit");
    let cases: Vec<_> = class.constants.values().filter(|constant| constant.is_case).map(|constant| &*constant.name).collect();

    assert_eq!(cases, ["Hearts", "Spades"]);
}

#[test]
fn a_constant_can_name_a_case() {
    assert_eq!(php(SUIT).constant("Suit", "Wild"), Value::Case { class: "Suit".into(), name: "Spades".into() });
}

#[test]
fn a_case_has_a_value() {
    assert_eq!(php(SUIT).constant("Suit", "TEXT"), Value::Constant(Constant::text("H")));
}

#[test]
fn an_enum_with_values_has_three_methods() {
    let class = php(SUIT).found("Suit");

    assert_eq!(class.methods.keys().map(|name| &**name).collect::<Vec<_>>(), ["cases", "from", "tryfrom"]);
    assert_eq!(&*class.methods["cases"].scope.class, "Suit");
    assert!(!class.methods["cases"].flags.is_abstract);
}

#[test]
fn an_enum_without_values_has_one_method() {
    let class = php("enum Suit { case Hearts; }").found("Suit");

    assert_eq!(class.methods.keys().map(|name| &**name).collect::<Vec<_>>(), ["cases"]);
}

#[test]
fn an_enum_has_its_interfaces() {
    let class = php(SUIT).found("Suit");

    assert_eq!(class.interfaces.iter().map(|one| &**one.name()).collect::<Vec<_>>(), ["UnitEnum", "BackedEnum"]);
}

#[test]
fn an_enum_has_the_property_of_its_value() {
    let class = php(SUIT).found("Suit");

    assert_eq!(class.properties.keys().map(|name| &**name).collect::<Vec<_>>(), ["name", "value"]);
}
