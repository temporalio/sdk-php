use crate::project::{php, project};
use twa_php::declaration::Visibility;
use twa_php::index::missing::Gap;

const TWO: &str = "trait A { function run() {} } trait B { function run() {} }";

#[test]
fn a_method_of_a_trait_has_the_scope_of_the_class() {
    let class = php("trait T { function run() {} } class A { use T; }").found("A");

    assert_eq!(&*class.methods["run"].scope.class, "A");
    assert_eq!(&*class.methods["run"].declared_in, "T");
}

#[test]
fn a_method_of_a_trait_of_a_parent_has_the_scope_of_the_parent() {
    let class = php("trait T { function run() {} } class A { use T; } class B extends A {}").found("B");

    assert_eq!(&*class.methods["run"].scope.class, "A");
}

#[test]
fn a_method_of_a_nested_trait_has_the_scope_of_the_class() {
    let class = php("trait T { function run() {} } trait U { use T; } class A { use U; }").found("A");

    assert_eq!(&*class.methods["run"].scope.class, "A");
}

#[test]
fn an_own_method_is_before_a_method_of_a_trait() {
    let class = php("trait T { function run() {} } class A { use T; function run() {} }").found("A");

    assert_eq!(&*class.methods["run"].declared_in, "A");
}

#[test]
fn a_method_of_a_trait_is_before_a_method_of_a_parent() {
    let class = php("trait T { function run() {} } class A { function run() {} } class B extends A { use T; }").found("B");

    assert_eq!(&*class.methods["run"].declared_in, "T");
}

#[test]
fn an_abstract_method_of_a_trait_does_not_hide_a_method_of_a_parent() {
    let class = php("trait T { abstract function run(); } class A { function run() {} } class B extends A { use T; }").found("B");

    assert_eq!(&*class.methods["run"].declared_in, "A");
}

#[test]
fn an_abstract_method_of_a_trait_does_not_hide_a_method_of_a_second_trait() {
    let class = php("trait T { abstract function run(); } trait U { function run() {} } class A { use T, U; }").found("A");

    assert_eq!(&*class.methods["run"].declared_in, "U");
}

#[test]
fn a_precedence_selects_the_method() {
    let class = php(&format!("{TWO} class C {{ use A, B {{ B::run insteadof A; }} }}")).found("C");

    assert_eq!(&*class.methods["run"].declared_in, "B");
    assert_eq!(class.gaps, []);
}

#[test]
fn an_alias_gives_a_second_name_to_an_excluded_method() {
    let class = php(&format!("{TWO} class C {{ use B, A {{ B::run insteadof A; A::run as walk; }} }}")).found("C");

    assert_eq!(&*class.methods["walk"].declared_in, "A");
}

#[test]
fn an_alias_keeps_the_first_name() {
    let class = php("trait T { function run() {} } class A { use T { run as walk; } }").found("A");

    assert_eq!(class.methods.keys().map(|name| &**name).collect::<Vec<_>>(), ["walk", "run"]);
}

#[test]
fn an_alias_without_a_name_changes_the_visibility() {
    let class = php("trait T { function run() {} } class A { use T { run as protected; } }").found("A");

    assert_eq!(class.methods["run"].flags.visibility, Visibility::Protected);
}

#[test]
fn an_alias_with_a_name_does_not_change_the_first_method() {
    let class = php("trait T { function run() {} } class A { use T { run as private walk; } }").found("A");

    assert_eq!(class.methods["run"].flags.visibility, Visibility::Public);
    assert_eq!(class.methods["walk"].flags.visibility, Visibility::Private);
}

#[test]
fn an_alias_names_a_trait_of_its_namespace() {
    let trait_file = "<?php namespace Lib; trait T { function run() {} }";
    let class_file = "<?php namespace App; use Lib\\T; class A { use T { T::run as walk; } }";
    let project = project(&[("composer.json", r#"{"autoload": {"classmap": ["src"]}}"#), ("src/T.php", trait_file), ("src/A.php", class_file)]);

    assert_eq!(&*project.found("App\\A").methods["walk"].declared_in, "Lib\\T");
}

#[test]
fn two_methods_without_a_precedence_are_a_fact() {
    let class = php(&format!("{TWO} class C {{ use A, B; }}")).found("C");

    assert_eq!(class.gaps, [Gap::Clash { method: "run".into(), first: "A".into(), second: "B".into() }]);
}

#[test]
fn one_method_that_comes_by_two_ways_is_no_clash() {
    let class = php("trait T { function run() {} } trait U { use T; } class A { use T, U; }").found("A");

    assert_eq!(class.gaps, []);
}

#[test]
fn an_abstract_method_that_a_parent_has_is_fulfilled() {
    let class = php("trait T { abstract function run(); } class A { function run() {} } class B extends A { use T; }").found("B");

    assert_eq!(class.fulfilled.len(), 1);
    assert_eq!(&*class.fulfilled[0].declared_in, "T");
}

#[test]
fn an_abstract_method_that_a_later_trait_has_is_fulfilled() {
    let class = php("trait T { abstract function run(); } trait U { function run() {} } class A { use T, U; }").found("A");

    assert_eq!(&*class.methods["run"].declared_in, "U");
    assert_eq!(&*class.fulfilled[0].declared_in, "T");
}

#[test]
fn an_abstract_method_that_no_class_has_is_not_fulfilled() {
    let class = php("trait T { abstract function run(); } abstract class A { use T; }").found("A");

    assert!(class.fulfilled.is_empty());
}
