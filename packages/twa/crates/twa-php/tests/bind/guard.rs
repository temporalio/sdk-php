use crate::result::of;

fn changed(property: &str, code: &str) -> String {
    of(&format!("class A {{ public {property}; }} function f() {{ $x = new A; $r =& $x->i; try {{ {code} }} catch (TypeError $e) {{ return 'error'; }} }}"))
}

#[test]
fn a_reference_to_a_property_with_a_type_keeps_a_value_of_the_type() {
    assert_eq!(changed("int $i = 1", "$r = 6; return $x->i;"), "6");
}

#[test]
fn a_reference_to_a_property_with_a_type_refuses_a_different_value() {
    assert_eq!(changed("int $i = 1", "$r = []; return 1;"), "1, 'error'");
}

#[test]
fn a_reference_to_a_property_with_a_type_changes_a_value() {
    assert_eq!(changed("int $i = 1", "$r = '6'; return $r === '6';"), "false, true, 'error'");
}

#[test]
fn a_reference_to_a_property_without_a_type_takes_each_value() {
    assert_eq!(changed("$i = 1", "$r = 'z'; return $x->i;"), "'z'");
}

#[test]
fn a_reference_to_a_static_property_with_a_type_refuses_a_different_value() {
    let source = "class A { public static int $i = 1; } function f() { $r =& A::$i; try { $r = 'z'; return 1; } catch (TypeError $e) { return 2; } }";

    assert_eq!(of(source), "1, 2");
}

#[test]
fn an_item_goes_into_a_property_that_has_no_array_yet() {
    assert_eq!(of("class A { public array $i; } function f() { $x = new A; $x->i[] = 1; return count($x->i); }"), "1");
}

#[test]
fn a_property_of_null_raises() {
    let source = "class A { public ?A $i = null; } function f() { $x = new A; try { $x->i->i = $x; return 1; } catch (Error $e) { return 2; } }";

    assert_eq!(of(source), "1, 2");
}
