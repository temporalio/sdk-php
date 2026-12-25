use crate::project::php;
use twa_ir::graph::Constant;
use twa_php::index::value::Value;

fn constant(text: &str, class: &str, name: &str) -> Value {
    php(text).constant(class, name)
}

fn int(value: i64) -> Value {
    Value::Constant(Constant::Int(value))
}

#[test]
fn a_constant_comes_from_a_parent() {
    assert_eq!(constant("class A { const X = 1; } class B extends A {}", "B", "X"), int(1));
}

#[test]
fn a_constant_comes_from_an_interface() {
    assert_eq!(constant("interface A { const X = 1; } class B implements A {}", "B", "X"), int(1));
}

#[test]
fn a_constant_comes_from_a_trait() {
    assert_eq!(constant("trait A { const X = 1; } class B { use A; }", "B", "X"), int(1));
}

#[test]
fn a_private_constant_does_not_come_from_a_parent() {
    assert_eq!(constant("class A { private const X = 1; } class B extends A {}", "B", "X").to_owned(), missing("absent: B::X"));
}

fn missing(text: &str) -> Value {
    let name = text.strip_prefix("absent: ").unwrap();

    Value::Missing(twa_php::index::missing::Missing::Absent(name.into()))
}

#[test]
fn self_in_a_constant_is_the_class_with_the_declaration() {
    assert_eq!(constant("class A { const X = 1; const Y = self::X; } class B extends A { const X = 2; }", "B", "Y"), int(1));
}

#[test]
fn self_in_a_constant_of_a_trait_is_the_class_that_uses_it() {
    assert_eq!(constant("trait T { const Y = self::X; } class A { use T; const X = 3; }", "A", "Y"), int(3));
}

#[test]
fn parent_in_a_constant_is_the_parent() {
    assert_eq!(constant("class A { const X = 1; } class B extends A { const X = parent::X + 1; }", "B", "X"), int(2));
}

#[test]
fn a_constant_that_names_itself_is_a_fact() {
    let endless = twa_php::index::missing::Missing::Endless("A::X".into());

    assert_eq!(constant("class A { const X = self::Y; const Y = self::Z; const Z = self::X; }", "A", "X"), Value::Missing(endless));
}

#[test]
fn a_constant_with_the_type_float_is_a_float() {
    assert_eq!(constant("class A { const float X = 1; }", "A", "X"), Value::Constant(Constant::Float(twa_ir::graph::Float(1.0))));
}

#[test]
fn a_constant_of_a_class_with_an_absent_parent_is_not_decided() {
    assert_eq!(constant("class A extends Lost {}", "A", "X"), missing("absent: Lost"));
}
