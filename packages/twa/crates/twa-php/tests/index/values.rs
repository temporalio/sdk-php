use crate::project::php;
use indexmap::IndexMap;
use twa_ir::graph::{Constant, Float, Key};
use twa_php::index::missing::Missing;
use twa_php::index::value::Value;

fn value(expression: &str) -> Value {
    php(&format!("class A {{ const LIST = ['a' => [5]]; const X = {expression}; }}")).constant("A", "X")
}

fn int(value: i64) -> Value {
    Value::Constant(Constant::Int(value))
}

#[test]
fn whole_numbers() {
    assert_eq!(value("(2 + 3 * 4 - 1) % 5 | 8"), int(11));
}

#[test]
fn a_sum_over_the_limit_is_a_float() {
    assert_eq!(value("9223372036854775807 + 1"), Value::Constant(Constant::Float(Float(9_223_372_036_854_775_808.0))));
}

#[test]
fn a_division_with_a_rest_is_a_float() {
    assert_eq!(value("7 / 2"), Value::Constant(Constant::Float(Float(3.5))));
}

#[test]
fn a_text_with_a_number() {
    assert_eq!(value("'v' . 2"), Value::Constant(Constant::text("v2")));
}

#[test]
fn a_condition_selects_one_side() {
    assert_eq!(value("1 > 2 ? 3 : 4"), int(4));
}

#[test]
fn an_absent_left_side_gives_the_right_side() {
    assert_eq!(value("null ?? 6"), int(6));
}

#[test]
fn an_array_has_the_keys_of_php() {
    let keys = [(Key::Int(7), int(1)), (Key::Int(8), int(2)), (Key::text("a"), int(3)), (Key::Int(1), int(4))];

    assert_eq!(value("['7' => 1, 2, 'a' => 3, true => 4]"), Value::Array(IndexMap::from(keys)));
}

#[test]
fn a_spread_gives_new_numbers() {
    let items = [(Key::Int(0), int(1)), (Key::Int(1), int(5))];

    assert_eq!(value("[1, ...self::LIST['a']]"), Value::Array(IndexMap::from(items)));
}

#[test]
fn an_element_of_a_constant() {
    assert_eq!(value("self::LIST['a'][0]"), int(5));
}

#[test]
fn a_name_of_a_class() {
    assert_eq!(value("\\Lib\\Other::class"), Value::Constant(Constant::text("Lib\\Other")));
}

#[test]
fn a_constant_of_php() {
    assert_eq!(value("JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT"), int(4_194_432));
}

#[test]
fn a_constant_of_the_platform_keeps_its_name() {
    assert_eq!(value("PHP_OS"), Value::GlobalConstant(vec!["PHP_OS".into()]));
}

#[test]
fn an_absent_class_in_an_array_does_not_hide_the_other_elements() {
    let items = [(Key::Int(0), Value::Missing(Missing::Absent("Lost".into()))), (Key::Int(1), int(1))];

    assert_eq!(value("[Lost::X, 1]"), Value::Array(IndexMap::from(items)));
}

#[test]
fn an_object_has_its_class_and_its_arguments() {
    let project = php("class A { function __construct(public $x = new Lib(1, two: 2)) {} }");
    let method = project.found("A").methods["__construct"].clone();
    let default = project.routine(method.function).routine.parameters[0].default.unwrap();
    let arguments = vec![(None, int(1)), (Some("two".into()), int(2))];

    assert_eq!(project.value(default, &method.scope), Value::Object { class: "Lib".into(), arguments });
}

#[test]
fn an_unknown_condition_is_the_reason() {
    assert_eq!(value("PHP_OS ? 1 : 2"), Value::Unknown("the constant PHP_OS".into()));
}

#[test]
fn an_unknown_part_of_a_sum_is_the_reason() {
    assert_eq!(value("Lost::X + 1"), Value::Missing(Missing::Absent("Lost".into())));
}

#[test]
fn an_element_that_the_array_does_not_have_is_not_decided() {
    assert_eq!(value("self::LIST['b']"), Value::Unknown("an element that the array does not have".into()));
}

#[test]
fn a_number_and_a_text_are_not_identical() {
    assert_eq!(value("1 === '1'"), Value::Constant(Constant::Bool(false)));
}

#[test]
fn a_real_constant_of_php() {
    assert_eq!(value("M_PI"), Value::Constant(Constant::Float(Float(std::f64::consts::PI))));
}

#[test]
fn an_unknown_key_makes_the_array_unknown() {
    assert_eq!(value("[PHP_OS => 1]"), Value::Unknown("the constant PHP_OS".into()));
}

#[test]
fn the_property_constant_in_a_default_is_the_name_of_the_property() {
    let project = php("class A { public $x = __PROPERTY__; }");
    let class = project.found("A");

    assert_eq!(project.value(class.properties["x"].default.unwrap(), &class.scope), Value::Constant(Constant::text("x")));
}
