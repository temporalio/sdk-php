use crate::result::of;

const THROWS: &str = "set_error_handler(function () { throw new Exception; });";

fn after(start: &str, step: &str) -> String {
    of(&format!(
        "class A {{ public $known = 1; }} function f() {{ $x = 1; {start} try {{ {step} return 'done'; }} catch (Exception $e) {{ return 'raised'; }} }}"
    ))
}

#[test]
fn a_step_that_warns_runs_the_handler() {
    for step in [
        "$a = $n;",
        "$a = [][5];",
        "$a = 'a' . [1];",
        "$a = new A; $a->other = 1;",
        "trigger_error('a');",
        "foreach (5 as $a) {}",
        "$a = (new A)->other;",
        "$a = 5; $b = $a['k'];",
    ] {
        assert_eq!(after(THROWS, step), "'done', 'raised'", "{step}");
    }
}

#[test]
fn a_step_that_does_not_warn_runs_no_handler() {
    for step in [
        "$a = [1]; $b = $a[0] + 1;",
        "$a = $n ?? 1;",
        "$a = 'a' . 1;",
        "$a = new A; $a->known = 2;",
        "$a = isset($n);",
        "foreach ([1] as $a) {}",
        "$a = (new A)->known;",
    ] {
        assert_eq!(after(THROWS, step), "'done'", "{step}");
    }
}

#[test]
fn a_program_without_a_handler_raises_no_warning() {
    assert_eq!(after("", "$a = $n;"), "'done'");
}

#[test]
fn the_handler_before_runs_again_after_a_restore() {
    assert_eq!(after(&format!("{THROWS} set_error_handler(null); restore_error_handler();"), "$a = $n;"), "'done', 'raised'");
}

#[test]
fn a_handler_can_change_a_shared_variable() {
    let source = "function f() { $x = 1; set_error_handler(function () use (&$x) { $x = 2; return true; }); $a = $n; return $x === 1; }";

    assert_eq!(of(source), "false, true");
}
