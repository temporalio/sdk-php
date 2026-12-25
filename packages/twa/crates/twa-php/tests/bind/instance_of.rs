use crate::project::project;
use crate::result::{of, of_project};

#[test]
fn a_class_and_its_parents_are_true() {
    assert_eq!(
        of(
            "interface I {} class A implements I {} class B extends A {} function f() { $b = new B; return [$b instanceof A, $b instanceof I, $b instanceof Countable]; }"
        ),
        "[true, true, false]"
    );
}

#[test]
fn a_text_names_the_class() {
    assert_eq!(of("class A {} function f() { $a = 'A'; return new A instanceof $a; }"), "true");
}

#[test]
fn an_object_gives_its_class() {
    assert_eq!(of("class A {} class B extends A {} function f() { $a = new A; $b = new B; return [$b instanceof $a, $a instanceof $b]; }"), "[true, false]");
}

#[test]
fn a_value_that_names_no_class_is_unknown() {
    assert_eq!(
        of("function f() { $a = 1; return new ArrayObject instanceof $a; }"),
        "null, false, true, int, float, text, array, object, closure, unknown: a value that names no class"
    );
}

#[test]
fn a_known_name_of_a_class_has_an_answer() {
    let classes = "interface I {} class A implements I {}";

    assert_eq!(of(&format!("{classes} function f() {{ return [is_a('A', 'I', true), is_a('I', 'A', true), is_a(new A, 'I')]; }}")), "[true, false, true]");
}

fn existing(body: &str) -> String {
    let composer = r#"{"autoload": {"files": ["src/all.php"], "psr-4": {"App\\": "app"}}}"#;
    let all = format!("<?php class Late {{}} function f() {{ {body} }}");
    let own = [("app/I.php", "interface I {}"), ("app/A.php", "class A {}"), ("app/E.php", "enum E {}")];
    let own = own.map(|(path, text)| (path, format!("<?php namespace App; {text}")));
    let files = [("composer.json", composer), ("src/all.php", &all)].into_iter().chain(own.iter().map(|(path, text)| (*path, text.as_str())));

    of_project(&project(&files.collect::<Vec<_>>()))
}

#[test]
fn a_known_name_of_a_class_exists() {
    let answers = "[class_exists('App\\A'), class_exists('App\\I'), interface_exists('App\\I'), enum_exists('App\\E'), class_exists('App\\E')]";

    assert_eq!(existing(&format!("return {answers};")), "[true, false, true, true, true]");
}

#[test]
fn a_class_that_a_file_can_declare_later_exists_perhaps() {
    assert_eq!(existing("return class_exists('Late');"), "false, true");
}

#[test]
fn a_name_without_a_known_class_exists_perhaps() {
    assert_eq!(of("function f() { return class_exists('Absent'); }"), "false, true");
}

#[test]
fn a_class_that_is_not_loaded_exists_perhaps() {
    assert_eq!(existing("return class_exists('App\\A', false);"), "false, true");
}

#[test]
fn a_name_that_is_no_object_has_no_answer() {
    assert_eq!(of("class A {} function f() { return is_a('A', 'A'); }"), "false, true");
}

const TWO: &str = "class A {} function f() { return g(outside(), outside()); } function g(?A $a, ?A $b)";

#[test]
fn the_way_after_an_or_knows_that_both_parts_are_false() {
    assert_eq!(
        of(&format!("{TWO} {{ if (!$a instanceof A || !$b instanceof A) {{ return 1; }} return $a === null; }}")),
        "false, 1, unknown: the function outside"
    );
}

#[test]
fn the_way_into_an_and_knows_that_both_parts_are_true() {
    assert_eq!(
        of(&format!("{TWO} {{ if ($a instanceof A && $b instanceof A) {{ return $a === null; }} return 1; }}")),
        "false, 1, unknown: the function outside"
    );
}
