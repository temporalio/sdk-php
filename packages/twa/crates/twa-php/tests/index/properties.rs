use crate::project::php;

#[test]
fn a_property_of_a_parent_keeps_its_scope() {
    let class = php("class A { protected $x; } class B extends A {}").found("B");

    assert_eq!(&*class.properties["x"].scope.class, "A");
}

#[test]
fn a_private_property_of_a_parent_is_not_a_property_of_the_child() {
    let class = php("class A { private $x; } class B extends A {}").found("B");

    assert!(!class.properties.contains_key("x"));
}

#[test]
fn a_property_of_a_trait_has_the_scope_of_the_class() {
    let class = php("trait T { private $x; } class A { use T; }").found("A");

    assert_eq!(&*class.properties["x"].scope.class, "A");
}

#[test]
fn a_promoted_parameter_is_a_property() {
    let class = php("class A { function __construct(private readonly int $x) {} }").found("A");

    assert!(class.properties["x"].is_promoted);
    assert!(class.properties["x"].flags.is_readonly);
}

#[test]
fn a_property_of_a_readonly_class_is_readonly() {
    let class = php("readonly class A { public int $x; }").found("A");

    assert!(class.properties["x"].flags.is_readonly);
}

#[test]
fn a_hook_is_a_routine() {
    let project = php("class A { public int $x { get => 1; } }");
    let get = project.found("A").properties["x"].get.unwrap();

    assert_eq!(&*project.routine(get).routine.name, "$x::get");
}

#[test]
fn a_hook_that_the_child_does_not_change_comes_from_the_parent() {
    let project = php("class A { public int $x { get => 1; set {} } } class B extends A { public int $x { get => 2; } }");
    let (parent, child) = (project.found("A"), project.found("B"));

    assert_eq!(child.properties["x"].set, parent.properties["x"].set);
    assert_ne!(child.properties["x"].get, parent.properties["x"].get);
}

#[test]
fn a_property_of_an_interface_is_abstract() {
    let class = php("interface I { public int $x { get; } } abstract class A implements I {}").found("A");

    assert!(class.properties["x"].flags.is_abstract);
}

#[test]
fn a_plain_property_does_not_get_an_abstract_hook() {
    let class = php("abstract class A { abstract public $x { get; } } class B extends A { public $x; }").found("B");

    assert_eq!(class.properties["x"].get, None);
}

#[test]
fn a_property_with_a_hook_keeps_the_place_of_the_parent() {
    let class = php("class A { public $x; } class B extends A { public $x { get => 1; } }").found("B");

    assert!(!class.properties["x"].is_virtual);
}

#[test]
fn a_property_that_only_the_class_writes_is_final() {
    let class = php("class A { public private(set) int $x; }").found("A");

    assert!(class.properties["x"].flags.is_final);
}

#[test]
fn a_static_property_of_a_trait_is_before_a_property_of_a_parent() {
    let class = php("trait T { static $x; } class A { static $x; } class B extends A { use T; }").found("B");

    assert_eq!(&*class.properties["x"].scope.class, "B");
}

#[test]
fn a_property_of_a_parent_is_before_a_property_of_a_trait() {
    let class = php("trait T { public $x; } class A { public $x; } class B extends A { use T; }").found("B");

    assert_eq!(&*class.properties["x"].scope.class, "A");
}

#[test]
fn a_promoted_property_whose_hook_does_not_use_it_is_virtual() {
    let class = php("class A { function __construct(public int $x { get => 1; }) {} }").found("A");

    assert!(class.properties["x"].is_virtual);
}

#[test]
fn a_promoted_property_whose_hook_uses_it_is_not_virtual() {
    let class = php("class A { function __construct(public int $x { get => $this->x + 1; }) {} }").found("A");

    assert!(!class.properties["x"].is_virtual);
}

#[test]
fn a_virtual_property_gets_the_absent_hook_of_an_interface() {
    let project = php("interface I { public int $x { get; set; } } abstract class A implements I { public int $x { get => 1; } }");

    assert_eq!(project.found("A").properties["x"].set, project.found("I").properties["x"].set);
}

#[test]
fn a_plain_property_does_not_get_a_hook_of_an_interface() {
    let class = php("interface I { public int $x { get; set; } } class A implements I { public int $x; }").found("A");

    assert_eq!(class.properties["x"].set, None);
}

#[test]
fn a_readonly_property_gets_the_abstract_set_of_a_parent() {
    let project = php("abstract class A { abstract public int $x { get; set; } } abstract class B extends A { public readonly int $x; }");

    assert_eq!(project.found("B").properties["x"].set, project.found("A").properties["x"].set);
}
