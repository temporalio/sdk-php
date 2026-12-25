use crate::project::php;

fn interfaces(text: &str, class: &str) -> Vec<String> {
    php(text).found(class).interfaces.iter().map(|interface| interface.name().to_string()).collect()
}

#[test]
fn a_class_has_the_interfaces_of_its_interfaces() {
    assert_eq!(interfaces("interface A {} interface B {} interface C extends A, B {} class D implements C {}", "D"), ["C", "B", "A"]);
}

#[test]
fn a_class_has_the_interfaces_of_its_parent() {
    assert_eq!(interfaces("interface A {} interface B {} class C implements A {} class D extends C implements B {}", "D"), ["A", "B"]);
}

#[test]
fn a_class_with_a_text_form_is_stringable() {
    assert_eq!(interfaces("class A { function __toString() { return ''; } }", "A"), ["Stringable"]);
}

#[test]
fn a_class_with_a_text_form_of_a_trait_is_stringable() {
    assert_eq!(interfaces("trait T { function __toString(): string { return ''; } } class A { use T; }", "A"), ["Stringable"]);
}

#[test]
fn a_trait_with_a_text_form_is_not_stringable() {
    assert_eq!(interfaces("trait T { function __toString(): string { return ''; } }", "T"), Vec::<String>::new());
}

#[test]
fn the_text_interface_is_before_the_interfaces_of_the_interfaces() {
    let text = "interface A {} interface B extends A {} class C implements B { function __toString() { return ''; } }";

    assert_eq!(interfaces(text, "C"), ["B", "Stringable", "A"]);
}

#[test]
fn a_class_without_own_interfaces_reverses_the_interfaces_of_its_parent() {
    assert_eq!(interfaces("interface A {} interface B {} class C implements A, B {} class D extends C {}", "D"), ["B", "A"]);
}
