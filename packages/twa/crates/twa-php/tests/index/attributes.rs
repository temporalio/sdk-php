use crate::project::php;
use twa_ir::graph::Constant;
use twa_php::index::value::Value;

#[test]
fn an_attribute_has_its_name_and_its_values() {
    let project = php("namespace App; use Lib\\Mark; #[Mark('a', size: self::SIZE)] class A { const SIZE = 2; }");
    let class = project.found("App\\A");
    let attribute = &class.declaration.attributes[0];
    let values = [(None, Value::Constant(Constant::text("a"))), (Some("size".into()), Value::Constant(Constant::Int(2)))];

    assert_eq!(&*attribute.name, "Lib\\Mark");
    assert_eq!(project.attribute_arguments(attribute, &class.scope), values);
}

#[test]
fn a_method_has_its_attributes() {
    let class = php("class A { #[Mark] function run() {} }").found("A");

    assert_eq!(&*class.methods["run"].signature.attributes[0].name, "Mark");
}

#[test]
fn a_property_has_its_attributes() {
    let class = php("class A { #[Mark] public $x; }").found("A");

    assert_eq!(&*class.properties["x"].attributes[0].name, "Mark");
}

#[test]
fn a_promoted_property_has_the_attributes_of_the_parameter() {
    let class = php("class A { function __construct(#[Mark] public $x) {} }").found("A");

    assert_eq!(&*class.properties["x"].attributes[0].name, "Mark");
}

#[test]
fn a_constant_has_its_attributes() {
    let class = php("class A { #[Mark] const X = 1; }").found("A");

    assert_eq!(&*class.constants["X"].attributes[0].name, "Mark");
}

#[test]
fn the_self_of_an_attribute_in_a_trait_is_the_class() {
    let project = php("trait T { #[Mark(self::class)] function run() {} } class A { use T; }");
    let method = project.found("A").methods["run"].clone();

    assert_eq!(project.attribute_arguments(&method.signature.attributes[0], &method.scope), [(None, Value::Constant(Constant::text("A")))]);
}

#[test]
fn a_class_and_a_method_start_after_their_attributes() {
    let class = php("#[Mark]\nclass A {\n#[Mark]\nfunction run() {} }").found("A");

    assert_eq!(class.declaration.line, 3);
    assert_eq!(class.methods["run"].signature.line, 5);
}

#[test]
fn the_property_constant_in_an_attribute_is_the_name_of_the_property() {
    let project = php("class A { #[Mark(__PROPERTY__)] public $x; }");
    let class = project.found("A");

    assert_eq!(project.attribute_arguments(&class.properties["x"].attributes[0], &class.scope), [(None, Value::Constant(Constant::text("x")))]);
}
