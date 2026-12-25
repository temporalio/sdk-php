use crate::content::{call, int, object, text};
use twa_php::language::{LAST_ERRORS, function, method};

fn is_known(name: &str) -> bool {
    name.split_once("::").map_or_else(|| function(name), |(class, name)| method(class, name)).is_some()
}

fn readers_set_by(row: &str, name: &str, arguments: &[twa_ir::value::Content]) -> Vec<&'static str> {
    let effect = call(name, arguments);

    LAST_ERRORS.iter().filter(|error| error.is_set_by(row, &effect)).map(|error| error.readers[0]).collect()
}

#[test]
fn each_function_of_a_last_error_is_a_function_of_php() {
    let names = LAST_ERRORS.iter().flat_map(|error| error.readers.iter().chain(error.setters));

    assert_eq!(names.filter(|name| !is_known(name)).collect::<Vec<_>>(), Vec::<&&str>::new());
}

#[test]
fn a_call_sets_the_last_error_of_its_kind() {
    assert_eq!(readers_set_by("json_decode", "json_decode", &[text("1")]), ["json_last_error"]);
    assert_eq!(readers_set_by("preg_split", "preg_split", &[text("/a/"), text("a")]), ["preg_last_error"]);
    assert_eq!(readers_set_by("DateTime::__construct", "DateTime::__construct", &[object("DateTime"), text("now")]), ["date_get_last_errors"]);
    assert_eq!(readers_set_by("strlen", "strlen", &[text("a")]), [""; 0]);
}

#[test]
fn a_call_that_throws_its_error_sets_no_last_error() {
    assert_eq!(readers_set_by("json_encode", "json_encode", &[int(1), int(1 << 22)]), [""; 0]);
}
