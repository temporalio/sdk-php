use crate::project::php;
use twa_php::declaration::Type;
use twa_php::rows::Relative;

const FAMILY: &str = "class A {} class B extends A { function run(self $a, parent $b): static {} } class C extends B {}";

#[test]
fn self_is_the_class_of_the_method() {
    let scope = php(FAMILY).found("C").methods["run"].scope.clone();

    assert_eq!(scope.relative(Relative::Scope, &"C".into()), Some("B".into()));
}

#[test]
fn static_is_the_called_class() {
    let scope = php(FAMILY).found("C").methods["run"].scope.clone();

    assert_eq!(scope.relative(Relative::Late, &"C".into()), Some("C".into()));
}

#[test]
fn parent_is_the_parent_of_the_class_of_the_method() {
    let scope = php(FAMILY).found("C").methods["run"].scope.clone();

    assert_eq!(scope.relative(Relative::Parent, &"C".into()), Some("A".into()));
}

#[test]
fn parent_in_a_trait_is_the_parent_of_the_class_that_uses_it() {
    let scope = php("trait T { function run() {} } class A {} class B extends A { use T; }").found("B").methods["run"].scope.clone();

    assert_eq!(scope.relative(Relative::Parent, &"B".into()), Some("A".into()));
}

#[test]
fn a_type_gets_the_names_of_its_scope() {
    let class = php(FAMILY).found("C");
    let method = &class.methods["run"];
    let types: Vec<_> = method.signature.parameters.iter().map(|parameter| method.scope.hint(parameter.hint.as_ref().unwrap())).collect();

    assert_eq!(types, [Type::Class("B".into()), Type::Class("A".into())]);
}
