use crate::result::of;

const SUIT: &str = "enum Suit: string { case A = 'a'; case B = 'b'; const C = self::B; }";

#[test]
fn from_gives_the_case() {
    assert_eq!(of(&format!("{SUIT} function f() {{ return Suit::from('b')->name; }}")), "'B'");
}

#[test]
fn from_without_a_case_throws() {
    assert_eq!(of(&format!("{SUIT} function f() {{ try {{ return Suit::from('c'); }} catch (ValueError) {{ return 1; }} }}")), "1");
}

#[test]
fn try_from_without_a_case_gives_null() {
    assert_eq!(of(&format!("{SUIT} function f() {{ return Suit::tryFrom('c'); }}")), "null");
}

#[test]
fn cases_gives_each_case() {
    assert_eq!(of(&format!("{SUIT} function f() {{ $all = Suit::cases(); return [$all[0]->name, $all[1]->name]; }}")), "['A', 'B']");
}

#[test]
fn a_case_is_the_same_as_itself() {
    assert_eq!(of(&format!("{SUIT} function f() {{ $suit = Suit::C; return [$suit === Suit::B, $suit === Suit::A]; }}")), "[true, false]");
}

#[test]
fn a_match_over_cases_takes_one_arm() {
    assert_eq!(of(&format!("{SUIT} function g($s) {{ return match ($s) {{ Suit::A => 1, Suit::B => 2 }}; }} function f() {{ return g(Suit::B); }}")), "2");
}

#[test]
fn a_case_that_is_not_known_has_the_value_of_some_case() {
    assert_eq!(of(&format!("{SUIT} class A {{ static Suit $s; }} function f() {{ return A::$s->value; }}")), "'a', 'b'");
}
