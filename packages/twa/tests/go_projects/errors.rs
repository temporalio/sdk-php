use crate::folder::{Folder, failure};
use std::process::Command;

const BROKEN: (&str, &str) = (
    "price/price.go",
    "\
package price

func Load() int { return price }
",
);
const WORKFLOW: (&str, &str) = (
    "app/order.go",
    "\
package app

import (
	\"example.com/news/price\"
	\"go.temporal.io/sdk/workflow\"
)

func Order(ctx workflow.Context) (int, error) {
	return price.Load(), nil
}

func Free(ctx workflow.Context) (int, error) {
	return 0, nil
}
",
);

#[test]
fn a_package_that_does_not_compile_is_undecided() {
    let folder = Folder::with(&[BROKEN, WORKFLOW]);
    assert_eq!(folder.check(), failure(
        "\
example.com/news/app.Order is undecided
    price/price.go:3 
        calls example.com/news/price.Load
            its package has an error, and Go does not compile it

Workflows: 2. Root functions: 0 red, 1 undecided, 1 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
",
    ));
}

#[test]
fn a_project_without_workflows_that_does_not_compile_is_an_error() {
    let folder = Folder::with(&[BROKEN]);
    let error = "Go does not compile the project: price/price.go:3: undefined: price";
    assert_eq!(folder.error(), Some(error.to_string()));
}

#[test]
fn a_project_without_a_go_file_is_an_error() {
    let folder = Folder::with(&[]);
    let error = "go list finds no Go package: go: warning: \"./...\" matched no packages";
    assert_eq!(folder.error(), Some(error.to_string()));
}

#[test]
fn a_computer_without_go_is_an_error() {
    let folder = Folder::with(&[WORKFLOW]);
    let mut twa = Command::new(env!("CARGO_BIN_EXE_twa"));
    let output = twa.arg(folder.path()).env("PATH", "").output();
    let output = output.expect("the program runs");
    let error = "twa needs Go to read a Go project, and the command go does not start: No such file or directory (os error 2)\n";
    assert_eq!(String::from_utf8(output.stderr).as_deref(), Ok(error));
    assert_eq!(output.status.code(), Some(1));
}
