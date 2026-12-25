use crate::project::{php, project};
use twa_php::index::missing::{Gap, Missing, Role};

const ROOT: &str = r#"{"autoload": {"psr-4": {"": ""}}}"#;

fn absent(role: Role, name: &str) -> Gap {
    Gap::Class { role, missing: Missing::Absent(name.into()) }
}

#[test]
fn an_absent_class_is_a_fact() {
    assert_eq!(php("").missing("App\\One"), "absent: App\\One");
}

#[test]
fn an_absent_parent_is_a_fact_of_the_child() {
    assert_eq!(php("class One extends Lost {}").found("One").gaps, [absent(Role::Parent, "Lost")]);
}

#[test]
fn an_absent_interface_is_a_fact_of_the_child() {
    assert_eq!(php("class One implements Lost {}").found("One").gaps, [absent(Role::Interface, "Lost")]);
}

#[test]
fn an_absent_trait_is_a_fact_of_the_child() {
    assert_eq!(php("class One { use Lost; }").found("One").gaps, [absent(Role::Trait, "Lost")]);
}

#[test]
fn a_class_that_extends_itself_is_a_fact() {
    let project = php("class One extends Two {} class Two extends One {}");
    let two = project.found("One").parent.clone().unwrap();

    assert_eq!(two.gaps, [Gap::Class { role: Role::Parent, missing: Missing::Endless("One".into()) }]);
}

#[test]
fn two_declarations_in_one_file_are_not_decided() {
    let project = php("if (PHP_VERSION_ID > 80400) { class One {} }\nelse { class One {} }");

    assert_eq!(project.missing("One"), "repeated: One in src/all.php:2, src/all.php:3");
}

#[test]
fn a_file_that_php_does_not_compile_is_a_fact_with_its_place() {
    let project = project(&[("composer.json", ROOT), ("One.php", "<?php\nclass One { public void $a; }")]);

    assert_eq!(project.missing("One"), "unreadable: One.php:2: Property One::$a cannot have type void");
}

#[test]
fn a_method_that_an_absent_parent_can_have_is_not_decided() {
    let class = php("class One extends Lost {}").found("One");

    assert_eq!(class.method("run").map(|method| method.is_some()), Err(Missing::Absent("Lost".into())));
}

#[test]
fn a_method_of_a_parent_that_an_absent_trait_can_replace_is_not_decided() {
    let class = php("class Base { function run() {} } class One extends Base { use Lost; }").found("One");

    assert_eq!(class.method("run").map(|method| method.is_some()), Err(Missing::Absent("Lost".into())));
}

#[test]
fn an_own_method_is_certain_with_an_absent_parent() {
    let class = php("class One extends Lost { function run() {} }").found("One");

    assert_eq!(class.method("RUN").map(|method| method.is_some()), Ok(true));
}

#[test]
fn a_file_that_php_does_not_compile_is_refused_by_php() {
    let project = project(&[("composer.json", ROOT), ("One.php", "<?php\nclass One { public void $a; }")]);
    let Err(Missing::Unreadable { is_refused_by_php, .. }) = project.class("One") else { panic!() };

    assert!(is_refused_by_php);
}

#[test]
fn a_file_that_the_parser_does_not_read_is_not_refused_by_php() {
    let project = project(&[("composer.json", ROOT), ("One.php", "<?php\nclass One {")]);
    let Err(Missing::Unreadable { is_refused_by_php, .. }) = project.class("One") else { panic!() };

    assert!(!is_refused_by_php);
}
