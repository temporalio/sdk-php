use crate::project::php;
use twa_php::declaration::Type;

#[test]
fn a_method_of_a_parent_keeps_its_scope() {
    let class = php("class A { function run() {} } class B extends A {}").found("B");

    assert_eq!(&*class.methods["run"].scope.class, "A");
}

#[test]
fn an_own_method_is_before_a_method_of_a_parent() {
    let class = php("class A { function run() {} } class B extends A { function RUN() {} }").found("B");

    assert_eq!(&*class.methods["run"].name, "RUN");
}

#[test]
fn a_method_of_an_interface_is_abstract() {
    let class = php("interface A { function run(); } abstract class B implements A {}").found("B");

    assert_eq!(&*class.methods["run"].scope.class, "A");
    assert!(class.methods["run"].flags.is_abstract);
}

#[test]
fn a_method_of_a_parent_is_before_a_method_of_an_interface() {
    let class = php("interface I { function run(); } class A { function run() {} } class B extends A implements I {}").found("B");

    assert_eq!(&*class.methods["run"].scope.class, "A");
}

#[test]
fn the_text_form_gives_a_text() {
    let class = php("class A { function __toString() { return ''; } }").found("A");

    assert_eq!(class.methods["__tostring"].signature.result, Some(Type::Text));
}
