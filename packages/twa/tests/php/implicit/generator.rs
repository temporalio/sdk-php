use super::check;
use twa::graph::Colour::{Green, Red};

#[test]
fn the_body_of_a_generator_belongs_to_the_place_that_makes_it() {
    let code = "<?php
function red() { yield time(); }
function green() { yield 5; }
function walksRed() { foreach (red() as $x) {} }
function walksGreen() { foreach (green() as $x) {} }
function fromRed() { yield from red(); }
function walk(Generator $items) { foreach ($items as $x) {} }
function gives() { walk(red()); }
";
    let expected = [
        ("red", Red),
        ("green", Green),
        ("walksRed", Red),
        ("walksGreen", Green),
        ("fromRed", Red),
        ("walk", Green),
        ("gives", Red),
    ];
    check(code, &expected);
}
