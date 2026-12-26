use crate::tree::{named, project};
use twa::flow::{Captured, Parameter};

fn parameter(name: &str, is_shared: bool, takes_the_rest: bool) -> Parameter {
    Parameter {
        name: name.to_string(),
        is_shared,
        takes_the_rest,
    }
}

fn captured(name: &str, is_shared: bool) -> Captured {
    Captured {
        name: name.to_string(),
        is_shared,
    }
}

const CODE: &str = "<?php
function run($x, &$y, ...$list) {
    $f = function ($z) use ($x, &$y) { return $z; };
    $g = fn ($z) => $z + $x + count($list);
}
";

#[test]
fn a_function_has_its_parameters() {
    let project = project(CODE);
    let tree = project.tree(named(&project, "run")).unwrap();
    let expected = [
        parameter("x", false, false),
        parameter("y", true, false),
        parameter("list", false, true),
    ];
    assert_eq!(tree.parameters, expected);
    assert_eq!(tree.captured, []);
}

#[test]
fn a_closure_has_the_names_that_it_gets_from_outside() {
    let project = project(CODE);
    let tree = project.tree(named(&project, "{closure:run:3}")).unwrap();
    assert_eq!(tree.parameters, [parameter("z", false, false)]);
    assert_eq!(tree.captured, [captured("x", false), captured("y", true)]);
}

#[test]
fn an_arrow_function_gets_the_names_that_it_reads() {
    let project = project(CODE);
    let tree = project.tree(named(&project, "{closure:run:4}")).unwrap();
    assert_eq!(tree.parameters, [parameter("z", false, false)]);
    assert_eq!(
        tree.captured,
        [captured("list", false), captured("x", false)]
    );
}
