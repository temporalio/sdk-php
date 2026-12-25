use crate::project::{php, project_with};
use twa_php::index::Library;
use twa_php::index::source::Origin;

const MANIFEST: (&str, &str) = ("composer.json", r#"{"autoload": {"classmap": ["src"]}}"#);

fn library() -> Library {
    Library { absent: "Acme\\Sign", files: vec![("acme.php", "<?php namespace Acme; class Sign {} class Other {}")] }
}

#[test]
fn a_class_of_php_is_known() {
    let class = php("final class Failure extends \\RuntimeException {}").found("Failure");

    assert_eq!(&*class.methods["getmessage"].scope.class, "Exception");
}

#[test]
fn a_class_of_php_is_before_a_class_of_the_project() {
    assert_eq!(php("interface Stringable { const OWN = 1; }").path("Stringable"), "php://Stringable");
}

#[test]
fn a_library_gives_the_classes_of_an_absent_package() {
    let project = project_with(&[MANIFEST], vec![library()]);

    assert_eq!(project.unit_with("Acme\\Other").origin, Origin::Library);
}

#[test]
fn a_library_is_not_used_for_an_installed_package() {
    let project = project_with(&[MANIFEST, ("src/a.php", "<?php namespace Acme; class Sign {}")], vec![library()]);

    assert_eq!(project.missing("Acme\\Other"), "absent: Acme\\Other");
}
