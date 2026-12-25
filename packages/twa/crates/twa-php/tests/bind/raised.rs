use crate::result::of;

#[test]
fn a_change_of_a_part_of_a_scalar_raises() {
    assert_eq!(of("function f() { $a = 5; try { $a[0] -= 1; } catch (Error $e) { return 1; } return 2; }"), "1, 2");
    assert_eq!(of("function f() { $a = null; try { $a->p += 1; } catch (Error $e) { return 1; } return 2; }"), "1, 2");
}

#[test]
fn a_step_of_a_part_of_a_scalar_raises() {
    assert_eq!(of("function f() { $a = true; try { $a->p++; } catch (Error $e) { return 1; } return 2; }"), "1, 2");
}

#[test]
fn a_change_of_an_item_of_an_array_raises_nothing() {
    assert_eq!(of("function f() { $a = [3]; try { $a[0] -= 1; } catch (Error $e) { return 1; } return 2; }"), "2");
}

#[test]
fn a_literal_with_unknown_keys_that_are_free_raises_nothing() {
    assert_eq!(of("function f() { try { $a = [rand() => 1, 2]; } catch (Error $e) { return 1; } return 2; }"), "1, 2");
    assert_eq!(of("function f() { try { $a = ['a' => rand(), 2]; } catch (Error $e) { return 1; } return 2; }"), "2");
}

#[test]
fn two_silent_calls_restore_the_error_level() {
    assert_eq!(of("function f() { $a = error_reporting(); @strlen('a'); $b = error_reporting(); return $a === $b; }"), "false, true");
}
