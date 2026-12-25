use crate::result::of;

#[test]
fn nothing_follows_the_last_key() {
    let source = "function f() { try { $a = [PHP_INT_MAX => 1]; $a[] = 2; } catch (Error $e) { return 3; } return 4; }";

    assert_eq!(of(source), "3, 4");
}

#[test]
fn a_spread_after_the_last_key_can_raise() {
    assert_eq!(of("function f() { try { $a = [PHP_INT_MAX => 1, ...[2]]; } catch (Error $e) { return 3; } return 4; }"), "3, 4");
}
