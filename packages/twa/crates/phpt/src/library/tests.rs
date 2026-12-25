use crate::check::bench::Bench;
use interpreter::host::Stop;
use interpreter::value::{Array, Key, Slot, Value, cell};
use std::rc::Rc;

fn answer(name: &str, arguments: Vec<Value>) -> String {
    let mut bench = Bench::new(super::Shelf::new(), false);
    match bench.run(name, &mut arguments.into_iter().map(Some).collect()) {
        Ok(result) => drop(bench.run("var_dump", &mut vec![Some(result)])),
        Err(Stop::Thrown(message)) => bench.show(&message),
        Err(Stop::Unknown(reason)) => bench.show(&Value::from(format!("unknown: {reason}"))),
        Err(Stop::Exit | Stop::Fatal) => {}
    }

    String::from_utf8(bench.take()).unwrap()
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    values.into_iter().collect::<Array>().into()
}

fn text(text: &str) -> Value {
    Value::from(text)
}

#[test]
fn var_dump_marks_a_reference_with_two_owners() {
    let shared = cell(Value::Int(1));
    let array = Array { items: [(Key::Int(0), Slot::Reference(shared.clone()))].into_iter().collect(), ..Array::default() };

    assert_eq!(answer("var_dump", vec![array.into()]), "array(1) {\n  [0]=>\n  &int(1)\n}\nNULL\n");
}

#[test]
fn var_dump_stops_at_an_array_in_itself() {
    let itself = cell(list([]));
    let Value::Array(mut array) = itself.replace(Value::Null) else { unreachable!() };
    Rc::make_mut(&mut array).push(Slot::Reference(itself.clone()));
    itself.replace(Value::Array(array.clone()));

    assert_eq!(answer("var_dump", vec![Value::Array(array)]), "array(1) {\n  [0]=>\n  *RECURSION*\n}\nNULL\n");
}

#[test]
fn print_r_gives_the_text_when_it_must_return() {
    assert_eq!(answer("print_r", vec![list([Value::Int(1)]), Value::Bool(true)]), "string(23) \"Array\n(\n    [0] => 1\n)\n\"\n");
}

#[test]
fn var_export_splits_a_text_at_a_zero_byte() {
    assert_eq!(answer("var_export", vec![text("a\0b")]), "'a' . \"\\0\" . 'b'NULL\n");
}

#[test]
fn var_export_gives_a_whole_float_a_fraction() {
    assert_eq!(answer("var_export", vec![Value::Float(2.0)]), "2.0NULL\n");
}

#[test]
fn sprintf_puts_the_sign_before_the_zeros() {
    assert_eq!(answer("sprintf", vec![text("%+05d|%'*-6s|%.2f"), Value::Int(7), text("ab"), Value::Float(2.675)]), "string(17) \"+0007|ab****|2.67\"\n");
}

#[test]
fn sprintf_refuses_too_few_values() {
    assert_eq!(answer("sprintf", vec![text("%s %s"), Value::Int(1)]), "ArgumentCountError: 3 arguments are required, 2 given\n");
}

#[test]
fn printf_gives_the_length() {
    assert_eq!(answer("printf", vec![text("%x"), Value::Int(255)]), "ffint(2)\n");
}

#[test]
fn count_with_the_recursive_mode_counts_inner_items() {
    assert_eq!(answer("count", vec![list([list([Value::Null])]), Value::Int(1)]), "int(2)\n");
}

#[test]
fn absent_argument_is_an_error() {
    assert_eq!(answer("strlen", vec![]), "ArgumentCountError: strlen() expects exactly 1 argument, 0 given\n");
}

#[test]
fn argument_of_another_type_is_an_error() {
    assert_eq!(answer("strlen", vec![list([])]), "TypeError: strlen(): Argument #1 ($string) must be of type string, array given\n");
}

#[test]
fn null_for_a_scalar_is_deprecated() {
    assert_eq!(answer("strlen", vec![Value::Null]), "[8192] strlen(): Passing null to parameter #1 ($string) of type string is deprecated\nint(0)\n");
}

#[test]
fn float_with_a_fraction_for_an_integer_is_deprecated() {
    assert_eq!(answer("chr", vec![Value::Float(65.5)]), "[8192] Implicit conversion from float 65.5 to int loses precision\nstring(1) \"A\"\n");
}

#[test]
fn array_slice_numbers_the_integer_keys_again() {
    assert_eq!(answer("array_slice", vec![list([Value::Int(1), Value::Int(2)]), Value::Int(1)]), "array(1) {\n  [0]=>\n  int(2)\n}\n");
}

#[test]
fn range_of_symbols_goes_down() {
    assert_eq!(answer("range", vec![text("c"), text("a"), Value::Int(2)]), "array(2) {\n  [0]=>\n  string(1) \"c\"\n  [1]=>\n  string(1) \"a\"\n}\n");
}

#[test]
fn array_map_without_a_callback_joins_the_arrays() {
    assert_eq!(
        answer("array_map", vec![Value::Null, list([Value::Int(1)]), list([])]),
        "array(1) {\n  [0]=>\n  array(2) {\n    [0]=>\n    int(1)\n    [1]=>\n    NULL\n  }\n}\n"
    );
}

#[test]
fn absent_callback_is_an_error_with_the_reason() {
    assert_eq!(
        answer("call_user_func", vec![text("no")]),
        "TypeError: call_user_func(): Argument #1 ($callback) must be a valid callback, function \"no\" not found or invalid function name\n"
    );
}

#[test]
fn array_pop_gives_the_last_item() {
    assert_eq!(answer("array_pop", vec![list([Value::Int(1), Value::Int(2)])]), "int(2)\n");
}

#[test]
fn constant_that_is_absent_is_an_error() {
    assert_eq!(answer("constant", vec![text("NO")]), "Error: Undefined constant \"NO\"\n");
}

#[test]
fn unknown_value_in_an_array_is_unknown() {
    let unknown = interpreter::value::Unknown { line: 1, kind: "Yield".into(), reason: "why".into() };

    assert_eq!(answer("print_r", vec![list([Value::Unknown(Rc::new(unknown))])]), "unknown: why\n");
}
