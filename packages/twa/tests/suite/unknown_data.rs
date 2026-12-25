use crate::audit::audit;
use serde_json::{Value, json};

const UNKNOWN: &str = "a value that the model does not know";

fn class(name: &str) -> Value {
    let (_, report) = audit(&["tests/php/audit/unknown", &format!("target/audit-unknown/{name}")]);

    report["classes"].as_array().unwrap().iter().find(|class| class["class"] == format!("Example\\Unknown\\{name}")).unwrap().clone()
}

fn php_error(class: &Value) -> &Value {
    let outcome = class["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardNoPhpError").unwrap();

    &outcome["verdict"]
}

#[test]
fn text_result_that_a_private_method_compares_is_unknown() {
    let class = class("InParameter");

    assert_eq!(php_error(&class), "possible");
    assert_eq!(class["world"]["unknown"], json!({"results": ["state"]}));
}

#[test]
fn text_result_that_a_property_holds_is_unknown() {
    assert_eq!(php_error(&class("InProperty")), "possible");
}

#[test]
fn key_of_an_array_result_with_a_documented_shape_is_unknown() {
    let class = class("InShape");

    assert_eq!(php_error(&class), "possible");
    assert_eq!(class["world"]["results"], json!({"shape": [[], {"state": UNKNOWN}]}));
}

#[test]
fn key_of_an_array_result_without_a_docblock_is_unknown() {
    let class = class("InMap");

    assert_eq!(php_error(&class), "possible");
    assert_eq!(class["world"]["results"], json!({"map": [[], [UNKNOWN]]}));
}

#[test]
fn text_property_of_an_object_result_is_unknown() {
    let class = class("InObject");

    assert_eq!(php_error(&class), "possible");
    assert_eq!(class["world"]["results"], json!({"reply": [{"state": UNKNOWN}]}));
}

#[test]
fn text_property_that_a_method_of_the_result_compares_is_unknown() {
    assert_eq!(php_error(&class("InObjectMethod")), "possible");
}

#[test]
fn null_of_a_nullable_text_result_is_known() {
    let class = class("InNullable");

    assert_eq!(php_error(&class), "violated");
    assert_eq!(class["world"]["results"], json!({"optional": [null, UNKNOWN]}));
}
