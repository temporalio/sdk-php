use crate::project::php;
use twa_php::index::missing::Missing;

fn is_a(text: &str, class: &str, target: &str) -> Result<bool, Missing> {
    let project = php(text);

    project.is_a(&project.found(class), target)
}

#[test]
fn a_class_is_its_grandparent() {
    assert_eq!(is_a("class A {} class B extends A {} class C extends B {}", "C", "a"), Ok(true));
}

#[test]
fn a_class_is_an_interface_of_its_parent() {
    assert_eq!(is_a("interface A {} interface B extends A {} class C implements B {} class D extends C {}", "D", "A"), Ok(true));
}

#[test]
fn a_class_is_not_its_trait() {
    assert_eq!(is_a("trait A {} class B { use A; }", "B", "A"), Ok(false));
}

#[test]
fn an_absent_parent_can_be_the_target() {
    assert_eq!(is_a("class A {} class B extends Lost {}", "B", "A"), Err(Missing::Absent("Lost".into())));
}

#[test]
fn an_absent_interface_cannot_be_a_class() {
    assert_eq!(is_a("class A {} class B implements Lost {}", "B", "A"), Ok(false));
}

#[test]
fn an_absent_interface_can_be_an_interface() {
    assert_eq!(is_a("interface A {} class B implements Lost {}", "B", "A"), Err(Missing::Absent("Lost".into())));
}
