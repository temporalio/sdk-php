use twa_php::source::{Compiled, Problem, compile};

fn compiled(text: &str) -> Compiled {
    let source = format!("<?php\n{text}");

    compile(source.as_bytes(), &"a.php".into(), 0).unwrap_or_else(|problem| match problem {
        Problem::Unknown(line, message) | Problem::Fatal(line, message) | Problem::Parse(line, message) => panic!("line {line}: {message}"),
    })
}

fn notices(text: &str) -> Vec<String> {
    compiled(text).notices.into_iter().map(|notice| format!("{}: {} in line {}", notice.level, notice.message, notice.line)).collect()
}

#[test]
fn a_magic_method_that_is_not_public_gives_a_warning() {
    let notices = notices("class A {\n#[Mark]\nprivate function __get($name) {} }");

    assert_eq!(notices, ["Warning: The magic method A::__get() must have public visibility in line 4"]);
}

#[test]
fn a_private_constructor_gives_no_warning() {
    assert_eq!(notices("class A { private function __construct() {} }"), Vec::<String>::new());
}

#[test]
fn a_rule_of_a_trait_can_make_a_method_final() {
    assert_eq!(notices("class A { use T { run as final; } }"), Vec::<String>::new());
}

#[test]
fn a_global_constant_can_create_an_object_inside_an_expression() {
    assert_eq!(notices("const A = (null)?->{new Name};"), Vec::<String>::new());
}

#[test]
fn a_constant_can_be_a_static_closure() {
    assert_eq!(notices("const A = static function () { return 1; };"), Vec::<String>::new());
}

#[test]
fn a_constant_can_be_a_callable_of_a_function() {
    assert_eq!(notices("const A = strlen(...);"), Vec::<String>::new());
}

#[test]
fn a_constant_can_have_a_conversion() {
    assert_eq!(notices("const A = (int) '5';"), Vec::<String>::new());
}

#[test]
fn a_static_closure_can_name_the_object() {
    assert_eq!(notices("$run = static function () { return $this ?? null; };"), Vec::<String>::new());
}

#[test]
fn a_promoted_property_can_be_final() {
    assert_eq!(notices("class A { function __construct(final public int $x) {} }"), Vec::<String>::new());
}
