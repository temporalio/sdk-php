use twa_php::language;

#[test]
fn a_reference_comes_from_the_data() {
    let sort = language::function("sort").unwrap();

    assert_eq!(sort.parameters().len(), 2);
    assert_eq!(sort.parameters()[0].name, "array");
    assert!(sort.parameters()[0].is_written);
    assert!(!sort.parameters()[1].is_written);
    assert!(sort.parameters()[1].is_optional);
}

#[test]
fn an_unknown_name_has_no_function() {
    assert!(language::function("no_such_function").is_none());
}

#[test]
fn a_row_of_a_function_has_its_name() {
    assert_eq!(&*language::function("Trim").unwrap().row().name, "trim");
}

#[test]
fn errors_know_their_parents() {
    assert!(language::is_a("ArgumentCountError", "TypeError"));
    assert!(language::is_a("jsonexception", "Throwable"));
    assert!(!language::is_a("Error", "Exception"));
    assert!(language::is_a("Carbon\\CarbonImmutable", "DateTimeInterface"));
}

#[test]
fn an_interface_knows_the_classes_below() {
    let below = language::subclasses("DivisionByZeroError");

    assert_eq!(below, ["DivisionByZeroError".into()]);
}

#[test]
fn each_fact_belongs_to_a_function() {
    assert_eq!(language::orphans(), Vec::<&str>::new());
}
