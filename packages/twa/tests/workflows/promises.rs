use crate::colour::colours;
use crate::real_sdk;
use twa::graph::Colour::{self, Green, NotKnown, Red};

const CODE: &str = "<?php
namespace React\\Promise;

interface PromiseInterface
{
    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface;
}

class Promise implements PromiseInterface
{
    public function __construct(callable $resolver) { \\error_log($this->reason); }
    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface
    {
        \\error_log($this->reason);
        return new Promise(fn() => $this->settled->then($onFulfilled));
    }
}
";

fn in_the_package(file: &str, lines: &[&str]) -> Vec<Option<Colour>> {
    let functions = lines.iter().enumerate();
    let functions = functions.map(|(row, line)| {
        format!("function run{row}(React\\Promise\\PromiseInterface $promise) {{ {line}; }}\n")
    });
    let app = format!("<?php\n{}", functions.collect::<String>());
    let names: Vec<_> = (0..lines.len()).map(|row| format!("run{row}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    colours(&[(file, CODE), ("app.php", &app)], &names)
}

#[test]
fn each_package_of_the_promise_is_closed() {
    let lines = [
        "return $promise->then(fn($x) => $x)",
        "return $promise->then(fn($x) => \\uniqid($x))",
        "return new React\\Promise\\Promise(fn() => 1)",
        "return new React\\Promise\\Promise(fn() => \\uniqid())",
    ];
    let expected = vec![Some(Green), Some(Red), Some(Green), Some(Red)];
    let of_react = in_the_package("vendor/react/promise/src/Promise.php", &lines);
    let of_internal = in_the_package("vendor/internal/promise/src/Promise.php", &lines);
    assert_eq!(of_react, expected);
    assert_eq!(of_internal, expected);
}

#[test]
fn a_promise_of_a_different_library_is_examined() {
    let lines = ["return $promise->then(fn($x) => $x)"];
    let colours = in_the_package("vendor/other/promise/src/Promise.php", &lines);
    assert_eq!(colours, vec![Some(Red)]);
}

#[test]
fn a_promise_of_the_sdk_calls_the_given_function() {
    real_sdk::all_are(
        Red,
        "Copy $copy, PromiseInterface $promise",
        &[
            "return Workflow::timer(5)->then(fn() => \\uniqid())",
            "return Workflow::timer(5)->then($copy->id(...))",
            "return Workflow::timer(5)->then(null, fn() => \\uniqid())",
            "return Workflow::async(fn() => 1)->then('uniqid')",
            "return Promise::all([])->then([$copy, 'id'])",
            "return $promise->then(fn() => \\uniqid())",
        ],
    );
}

#[test]
fn a_promise_of_the_sdk_is_clean() {
    real_sdk::all_are(
        Green,
        "Copy $copy, PromiseInterface $promise",
        &[
            "return Workflow::timer(5)->then(fn($x) => $x)",
            "return Workflow::timer(5)->then($copy->length(...))",
            "return Workflow::async(fn() => 1)->then('strlen')",
            "return Promise::all([])->then(null, fn() => 1)",
            "return $promise->then(fn($x) => $x)",
        ],
    );
}

#[test]
fn a_function_that_is_not_known_is_not_clean() {
    real_sdk::all_are(
        NotKnown,
        "$given",
        &["return Workflow::timer(5)->then($given->handler)"],
    );
}
