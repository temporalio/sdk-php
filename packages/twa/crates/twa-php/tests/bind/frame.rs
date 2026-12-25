use crate::result::of;

#[test]
fn compact_reads_the_variables() {
    assert_eq!(of("function f() { $a = 1; $b = 2; return compact('a', 'b'); }"), "[1, 2]");
}

#[test]
fn extract_can_change_each_variable() {
    assert_eq!(
        of("function f() { $a = 1; extract(['a' => 2]); return $a; }"),
        "absent, null, false, true, int, float, text, array, object, closure, unknown: the variables that extract takes"
    );
}
